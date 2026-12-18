use serde::Serialize;
use tauri::State;

use crate::engine::Engine;

/// Today's totals for the Today page. JSON field names match `src/lib/api/types.ts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodaySummary {
    pub breaks_taken: u32,
    pub breaks_due: u32,
    pub screen_minutes: u32,
    pub longest_stretch_minutes: u32,
    pub next_break_in_minutes: Option<u32>,
}

#[tauri::command]
pub fn get_today(engine: State<'_, Engine>) -> TodaySummary {
    today(engine.next_break_in_ms())
}

/// The totals stay at zero until history is stored (M5); the next break is live.
fn today(next_break_in_ms: Option<u64>) -> TodaySummary {
    TodaySummary {
        breaks_taken: 0,
        breaks_due: 0,
        screen_minutes: 0,
        longest_stretch_minutes: 0,
        // Rounded up, so "1 min" shows until the card appears rather than "0 min".
        next_break_in_minutes: next_break_in_ms.map(|ms| ms.div_ceil(60_000) as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_serialises_with_the_frontend_field_names() {
        let json = serde_json::to_value(today(None)).unwrap();
        let mut keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "breaksDue",
                "breaksTaken",
                "longestStretchMinutes",
                "nextBreakInMinutes",
                "screenMinutes"
            ]
        );
        assert_eq!(json["nextBreakInMinutes"], serde_json::Value::Null);
    }

    #[test]
    fn next_break_rounds_up_to_whole_minutes() {
        let mins = |ms| today(Some(ms)).next_break_in_minutes;
        assert_eq!(mins(0), Some(0));
        assert_eq!(mins(1), Some(1));
        assert_eq!(mins(60_000), Some(1));
        assert_eq!(mins(60_001), Some(2));
        assert_eq!(mins(20 * 60_000), Some(20));
    }
}
