use serde::Serialize;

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

/// Placeholder until history is stored (M5): an empty day, nothing scheduled yet.
#[tauri::command]
pub fn get_today() -> TodaySummary {
    TodaySummary {
        breaks_taken: 0,
        breaks_due: 0,
        screen_minutes: 0,
        longest_stretch_minutes: 0,
        next_break_in_minutes: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_serialises_with_the_frontend_field_names() {
        let json = serde_json::to_value(get_today()).unwrap();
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
}
