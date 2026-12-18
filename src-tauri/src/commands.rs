use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::engine::Engine;
use crate::history::{self, HistoryState};
use crate::stats::DayTotals;
use crate::status;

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

/// Async, so the database read runs off the UI thread.
#[tauri::command]
pub async fn get_today(app: AppHandle) -> TodaySummary {
    let next = app.state::<Engine>().next_break_in_ms();
    let totals = app
        .state::<HistoryState>()
        .0
        .as_ref()
        .map(|h| h.today(history::wall_now_ms(), status::local_ms_since_midnight()))
        .unwrap_or_default();
    today(&totals, next)
}

fn today(t: &DayTotals, next_break_in_ms: Option<u64>) -> TodaySummary {
    TodaySummary {
        breaks_taken: t.taken,
        breaks_due: t.due,
        screen_minutes: t.screen_minutes(),
        longest_stretch_minutes: t.longest_stretch_minutes(),
        // Rounded up, so "1 min" shows until the card appears rather than "0 min".
        next_break_in_minutes: next_break_in_ms.map(|ms| ms.div_ceil(60_000) as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_serialises_with_the_frontend_field_names() {
        let json = serde_json::to_value(today(&DayTotals::default(), None)).unwrap();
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
        let mins = |ms| today(&DayTotals::default(), Some(ms)).next_break_in_minutes;
        assert_eq!(mins(0), Some(0));
        assert_eq!(mins(1), Some(1));
        assert_eq!(mins(60_000), Some(1));
        assert_eq!(mins(60_001), Some(2));
        assert_eq!(mins(20 * 60_000), Some(20));
    }
}
