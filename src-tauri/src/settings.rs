//! The user's settings (SPEC.md 2 and 6): one validated struct, saved as one JSON value in
//! the `settings` table. Anything the app window sends is checked here before it is used.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::scheduler::{Config, MIN, SEC};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    System,
    Day,
    Night,
    Scheduled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Retention {
    #[serde(rename = "90d")]
    Days90,
    #[serde(rename = "1y")]
    Year,
    #[serde(rename = "forever")]
    Forever,
}

impl Retention {
    pub fn ms(self) -> Option<u64> {
        const DAY: u64 = 24 * 60 * MIN;
        match self {
            Retention::Days90 => Some(90 * DAY),
            Retention::Year => Some(365 * DAY),
            Retention::Forever => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Voice {
    Calm,
    #[default]
    Bestie,
    Unhinged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FrameColor {
    #[default]
    Classic,
    Coral,
    Mint,
    Gold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CapColor {
    #[default]
    Navy,
    Plum,
    Sunset,
}

/// What Specs wears. Matches `Outfit` in `src/lib/specs.ts`. Unlocks are a game, not a
/// security boundary: the window may save any known item; the app only offers unlocked ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Outfit {
    pub frame: FrameColor,
    pub beanie: bool,
    pub scarf: bool,
    pub shades: bool,
    pub plant: bool,
    pub cap: CapColor,
}

/// The longest shortcut text accepted, far more than any real one needs.
const SHORTCUT_MAX: usize = 40;

/// Field names match `src/lib/api/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub interval_min: u32,
    pub break_sec: u32,
    pub idle_reset_min: u32,
    pub snooze_min: u32,
    pub pause_on_input: bool,
    /// Strict breaks: after a 5 s grace, input starts the eye break's countdown again.
    pub strict_breaks: bool,
    pub respect_fullscreen: bool,
    pub appearance: Appearance,
    /// "HH:MM", 24-hour.
    pub night_start: String,
    pub night_end: String,
    /// Sound cues when a card appears, when to look away and when to look back. A new
    /// key (it was an optional "chime", off): saved settings from before get the sounds.
    pub sounds: bool,
    /// How loud the cues are, 0 to 100. A new key: everyone starts at the quiet default, so
    /// a PC turned all the way up gets no fright.
    pub volume: u32,
    pub retention: Retention,
    /// The first-run Welcome window has been seen.
    pub welcomed: bool,
    /// The words the app speaks in.
    pub voice: Voice,
    /// A slow breathing ring on the card.
    pub breathing: bool,
    pub outfit: Outfit,
    /// The global shortcut for "Take a break now", like "Ctrl+Alt+Shift+B"; empty for none.
    pub shortcut: String,
    /// Mix small eye exercises (blink-along, near and far, a figure 8, palming) into breaks.
    pub exercises: bool,
    /// One short eye fact on each card.
    pub facts: bool,
    /// A longer stand-up break after every two hours of screen time.
    pub standup: bool,
    /// Count watching videos (no input, the screen kept awake) as screen time.
    pub watching: bool,
}

/// Screen time between stand-up breaks, and how long one lasts.
pub const STANDUP_EVERY_MIN: u64 = 120;
pub const STANDUP_MIN: u64 = 2;

impl Default for Settings {
    fn default() -> Self {
        Self {
            interval_min: 20,
            break_sec: 20,
            idle_reset_min: 5,
            snooze_min: 5,
            pause_on_input: true,
            strict_breaks: true,
            respect_fullscreen: true,
            appearance: Appearance::System,
            night_start: "19:00".into(),
            night_end: "07:00".into(),
            sounds: true,
            volume: DEFAULT_VOLUME,
            retention: Retention::Year,
            welcomed: false,
            voice: Voice::Bestie,
            breathing: false,
            outfit: Outfit::default(),
            shortcut: DEFAULT_SHORTCUT.into(),
            exercises: true,
            facts: true,
            standup: false,
            watching: true,
        }
    }
}

/// Ctrl+Alt alone is AltGr on many keyboards (AltGr+B types "{" on Czech, Slovak and
/// Hungarian ones), so the default adds Shift.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+Shift+B";

/// A shortcut as the Settings page writes it: modifiers and one key joined by "+", made of
/// letters, digits and a few names only. Whether Windows accepts it is checked when it is
/// registered (`shortcut.rs`).
pub fn is_shortcut(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.len() > SHORTCUT_MAX || !s.is_ascii() {
        return false;
    }
    let parts: Vec<&str> = s.split('+').collect();
    let (key, mods) = parts.split_last().expect("split gives at least one part");
    let is_mod = |m: &&str| matches!(*m, "Ctrl" | "Alt" | "Shift" | "Win");
    let key_ok = (key.len() == 1
        && key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
        || (key.len() <= 3
            && key.starts_with('F')
            && !key[1..].starts_with('0')
            && key[1..].parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)));
    let distinct = mods.iter().enumerate().all(|(i, m)| !mods[..i].contains(m));
    // A shortcut needs Ctrl or Alt, so it never swallows ordinary typing. Ctrl+Alt is AltGr
    // on many keyboards, so with a letter or digit it also needs Shift.
    let altgr = mods.contains(&"Ctrl") && mods.contains(&"Alt") && key.len() == 1;
    key_ok
        && (!altgr || mods.contains(&"Shift"))
        && !mods.is_empty()
        && mods.iter().all(is_mod)
        && distinct
        && mods.iter().any(|m| *m == "Ctrl" || *m == "Alt")
}

/// Allowed ranges, shown in the Settings page too.
pub const INTERVAL_MIN: (u32, u32) = (5, 120);
pub const BREAK_SEC: (u32, u32) = (5, 120);
pub const IDLE_RESET_MIN: (u32, u32) = (1, 60);
pub const SNOOZE_MIN: (u32, u32) = (1, 60);
pub const VOLUME: (u32, u32) = (0, 100);
/// About 18 dB under the clips' full level: clear at a normal PC volume, never a jolt at full.
pub const DEFAULT_VOLUME: u32 = 35;

fn in_range(name: &str, v: u32, (lo, hi): (u32, u32)) -> Result<(), String> {
    if (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(format!("{name} must be between {lo} and {hi}"))
    }
}

fn is_hhmm(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 2 || c.is_ascii_digit())
        && s[..2].parse::<u32>().is_ok_and(|h| h < 24)
        && s[3..].parse::<u32>().is_ok_and(|m| m < 60)
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        in_range("Remind me after", self.interval_min, INTERVAL_MIN)?;
        in_range("Look away for", self.break_sec, BREAK_SEC)?;
        in_range(
            "Count me as away after",
            self.idle_reset_min,
            IDLE_RESET_MIN,
        )?;
        in_range("Snooze for", self.snooze_min, SNOOZE_MIN)?;
        in_range("Volume", self.volume, VOLUME)?;
        if !is_hhmm(&self.night_start) || !is_hhmm(&self.night_end) {
            return Err("Night hours must be times like 19:00".into());
        }
        if !is_shortcut(&self.shortcut) {
            return Err("That shortcut can't be used. Try Ctrl+Alt+Shift and a letter.".into());
        }
        Ok(())
    }

    /// The reminder timings and quiet rule back to 20-20-20; looks and data stay.
    pub fn with_reminder_defaults(&self) -> Self {
        let d = Self::default();
        Self {
            interval_min: d.interval_min,
            break_sec: d.break_sec,
            idle_reset_min: d.idle_reset_min,
            snooze_min: d.snooze_min,
            pause_on_input: d.pause_on_input,
            strict_breaks: d.strict_breaks,
            respect_fullscreen: d.respect_fullscreen,
            ..self.clone()
        }
    }

    /// The scheduler's config, keeping its fixed rules (SPEC.md 2) as they are.
    pub fn config(&self, base: Config) -> Config {
        Config {
            interval_ms: u64::from(self.interval_min) * MIN,
            break_ms: u64::from(self.break_sec) * SEC,
            idle_reset_ms: u64::from(self.idle_reset_min) * MIN,
            snooze_ms: u64::from(self.snooze_min) * MIN,
            pause_on_input: self.pause_on_input,
            strict: self.strict_breaks,
            standup_every_ms: self.standup.then_some(STANDUP_EVERY_MIN * MIN),
            standup_ms: STANDUP_MIN * MIN,
            count_watching: self.watching,
            ..base
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Reads saved settings. Unknown, missing or out-of-range values fall back to the
    /// defaults field by field, so an older or damaged value never stops the app.
    pub fn from_json(s: &str) -> Self {
        let d = Self::default();
        let Ok(v) = serde_json::from_str::<serde_json::Value>(s) else {
            return d;
        };
        let field = |k: &str| v.get(k).cloned();
        let num = |k: &str, def: u32, r: (u32, u32)| {
            field(k)
                .and_then(|x| x.as_u64())
                .and_then(|x| u32::try_from(x).ok())
                .filter(|x| (r.0..=r.1).contains(x))
                .unwrap_or(def)
        };
        let flag = |k: &str, def: bool| field(k).and_then(|x| x.as_bool()).unwrap_or(def);
        let time = |k: &str, def: &str| {
            field(k)
                .and_then(|x| x.as_str().map(str::to_owned))
                .filter(|t| is_hhmm(t))
                .unwrap_or_else(|| def.to_owned())
        };
        Self {
            interval_min: num("intervalMin", d.interval_min, INTERVAL_MIN),
            break_sec: num("breakSec", d.break_sec, BREAK_SEC),
            idle_reset_min: num("idleResetMin", d.idle_reset_min, IDLE_RESET_MIN),
            snooze_min: num("snoozeMin", d.snooze_min, SNOOZE_MIN),
            pause_on_input: flag("pauseOnInput", d.pause_on_input),
            strict_breaks: flag("strictBreaks", d.strict_breaks),
            respect_fullscreen: flag("respectFullscreen", d.respect_fullscreen),
            appearance: field("appearance")
                .and_then(|x| serde_json::from_value(x).ok())
                .unwrap_or(d.appearance),
            night_start: time("nightStart", &d.night_start),
            night_end: time("nightEnd", &d.night_end),
            sounds: flag("sounds", d.sounds),
            volume: num("volume", d.volume, VOLUME),
            retention: field("retention")
                .and_then(|x| serde_json::from_value(x).ok())
                .unwrap_or(d.retention),
            welcomed: flag("welcomed", d.welcomed),
            voice: field("voice")
                .and_then(|x| serde_json::from_value(x).ok())
                .unwrap_or(d.voice),
            breathing: flag("breathing", d.breathing),
            outfit: field("outfit")
                .and_then(|x| serde_json::from_value(x).ok())
                .unwrap_or(d.outfit),
            shortcut: field("shortcut")
                .and_then(|x| x.as_str().map(str::to_owned))
                .filter(|t| is_shortcut(t))
                .unwrap_or(d.shortcut),
            exercises: flag("exercises", d.exercises),
            facts: flag("facts", d.facts),
            standup: flag("standup", d.standup),
            watching: flag("watching", d.watching),
        }
    }
}

/// The settings in use, shared by the commands, the card and the tray.
#[derive(Default)]
pub struct SettingsState(Mutex<Settings>);

impl SettingsState {
    pub fn get(&self) -> Settings {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn set(&self, s: Settings) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = s;
    }
}

fn minutes(hhmm: &str) -> Option<u64> {
    is_hhmm(hhmm)
        .then(|| hhmm[..2].parse::<u64>().unwrap_or(0) * 60 + hhmm[3..].parse::<u64>().unwrap_or(0))
}

impl Settings {
    /// Night or day for the card, from the Appearance setting. `None` means follow Windows,
    /// which the card's webview reads by itself. Matches `resolveTheme` in `src/lib/theme.ts`.
    pub fn night(&self, ms_since_midnight: u64) -> Option<bool> {
        match self.appearance {
            Appearance::System => None,
            Appearance::Day => Some(false),
            Appearance::Night => Some(true),
            Appearance::Scheduled => {
                let (Some(start), Some(end)) =
                    (minutes(&self.night_start), minutes(&self.night_end))
                else {
                    return Some(false);
                };
                let t = ms_since_midnight / MIN;
                Some(if start == end {
                    false
                } else if start < end {
                    t >= start && t < end
                } else {
                    t >= start || t < end
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn scheduled_night_crosses_midnight() {
        let s = Settings {
            appearance: Appearance::Scheduled,
            ..Settings::default()
        };
        let at = |h: u64, m: u64| s.night((h * 60 + m) * MIN);
        assert_eq!(at(18, 59), Some(false));
        assert_eq!(at(19, 0), Some(true));
        assert_eq!(at(2, 0), Some(true));
        assert_eq!(at(7, 0), Some(false));
        assert_eq!(Settings::default().night(0), None);
    }

    use super::*;

    #[test]
    fn defaults_are_20_20_20_and_valid() {
        let s = Settings::default();
        assert!(s.validate().is_ok());
        let c = s.config(Config::default());
        assert_eq!(c, Config::default());
    }

    #[test]
    fn out_of_range_values_are_refused() {
        let bad = |f: fn(&mut Settings)| {
            let mut s = Settings::default();
            f(&mut s);
            s.validate().is_err()
        };
        assert!(bad(|s| s.interval_min = 0));
        assert!(bad(|s| s.interval_min = 121));
        assert!(bad(|s| s.break_sec = 4));
        assert!(bad(|s| s.idle_reset_min = 0));
        assert!(bad(|s| s.snooze_min = 61));
        assert!(bad(|s| s.night_start = "24:00".into()));
        assert!(bad(|s| s.night_end = "7:00".into()));
        assert!(bad(|s| s.night_end = "07:0a".into()));
        assert!(!bad(|s| s.night_start = "23:59".into()));
    }

    #[test]
    fn json_uses_the_frontend_names_and_round_trips() {
        let s = Settings::default();
        let v: serde_json::Value = serde_json::from_str(&s.to_json()).unwrap();
        assert_eq!(v["intervalMin"], 20);
        assert_eq!(v["appearance"], "system");
        assert_eq!(v["retention"], "1y");
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn unknown_fields_are_refused_from_the_window() {
        let mut v: serde_json::Value =
            serde_json::from_str(&Settings::default().to_json()).unwrap();
        v["sneaky"] = serde_json::json!(true);
        assert!(serde_json::from_value::<Settings>(v).is_err());
    }

    #[test]
    fn damaged_saved_values_fall_back_field_by_field() {
        let s = Settings::from_json(
            r#"{"intervalMin":30,"breakSec":99999,"appearance":"purple","nightStart":"x","sounds":false}"#,
        );
        assert_eq!(s.interval_min, 30);
        assert_eq!(s.break_sec, 20);
        assert_eq!(s.appearance, Appearance::System);
        assert_eq!(s.night_start, "19:00");
        assert!(!s.sounds);
        // The old optional chime's switch is not the sounds' switch.
        assert!(Settings::from_json(r#"{"chime":false}"#).sounds);
        assert_eq!(Settings::from_json("not json"), Settings::default());
    }

    #[test]
    fn volume_starts_quiet_and_keeps_to_its_range() {
        // Saved before there was a volume: the quiet default, not full blast.
        assert_eq!(
            Settings::from_json(r#"{"sounds":true}"#).volume,
            DEFAULT_VOLUME
        );
        assert_eq!(Settings::from_json(r#"{"volume":80}"#).volume, 80);
        assert_eq!(Settings::from_json(r#"{"volume":0}"#).volume, 0);
        assert_eq!(
            Settings::from_json(r#"{"volume":180}"#).volume,
            DEFAULT_VOLUME
        );
        assert_eq!(
            Settings::from_json(r#"{"volume":"loud"}"#).volume,
            DEFAULT_VOLUME
        );
    }

    #[test]
    fn settings_from_before_the_specs_update_get_the_new_defaults() {
        let s = Settings::from_json(r#"{"intervalMin":30,"sounds":false,"welcomed":true}"#);
        assert_eq!(s.voice, Voice::Bestie);
        assert!(!s.breathing);
        assert_eq!(s.outfit, Outfit::default());
        assert_eq!(s.shortcut, DEFAULT_SHORTCUT);
        // A damaged outfit or shortcut falls back alone.
        let s = Settings::from_json(
            r#"{"voice":"unhinged","outfit":{"frame":"rainbow"},"shortcut":"A"}"#,
        );
        assert_eq!(s.voice, Voice::Unhinged);
        assert_eq!(s.outfit, Outfit::default());
        assert_eq!(s.shortcut, DEFAULT_SHORTCUT);
        let v: serde_json::Value = serde_json::from_str(&Settings::default().to_json()).unwrap();
        assert_eq!(v["voice"], "bestie");
        assert_eq!(v["outfit"]["frame"], "classic");
        assert_eq!(v["outfit"]["cap"], "navy");
    }

    #[test]
    fn shortcuts_need_ctrl_or_alt_and_one_plain_key() {
        // The same cases as the Settings page's own check (src/lib/shortcut.test.ts).
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../src/lib/shortcut-cases.json")).unwrap();
        for ok in cases["good"].as_array().unwrap() {
            assert!(is_shortcut(ok.as_str().unwrap()), "{ok}");
        }
        for bad in cases["bad"].as_array().unwrap() {
            assert!(!is_shortcut(bad.as_str().unwrap()), "{bad}");
        }
        assert!(is_shortcut(DEFAULT_SHORTCUT));
        let long = format!("{}B", "Ctrl+".repeat(10));
        assert!(!is_shortcut(&long));
        let s = Settings {
            shortcut: "Shift+B".into(),
            ..Settings::default()
        };
        assert!(s.validate().is_err());
    }

    #[test]
    fn restoring_defaults_keeps_looks_and_data_choices() {
        let s = Settings {
            interval_min: 45,
            appearance: Appearance::Night,
            retention: Retention::Forever,
            welcomed: true,
            ..Settings::default()
        };
        let r = s.with_reminder_defaults();
        assert_eq!(r.interval_min, 20);
        assert_eq!(r.appearance, Appearance::Night);
        assert_eq!(r.retention, Retention::Forever);
        assert!(r.welcomed);
    }
}
