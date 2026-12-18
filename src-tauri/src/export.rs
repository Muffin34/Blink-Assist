//! The CSV export (SPEC.md 6): every break and stretch of screen time, one row each, with
//! times in UTC. Only numbers and fixed words are written, so no cell can start a formula.

use crate::recorder::BreakRow;
use crate::stats::SpanRec;

pub const HEADER: &str = "type,start_utc,shown_utc,end_utc,outcome,held_seconds,paused_seconds";

/// Unix milliseconds as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn iso_utc(ms: u64) -> String {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's days-to-civil algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

pub fn csv(breaks: &[BreakRow], spans: &[SpanRec]) -> String {
    let mut out = String::with_capacity(64 * (breaks.len() + spans.len() + 1));
    out.push_str(HEADER);
    out.push_str("\r\n");
    for b in breaks {
        out.push_str(&format!(
            "break,{},{},{},{},{},{}\r\n",
            iso_utc(b.due_at),
            b.shown_at.map(iso_utc).unwrap_or_default(),
            iso_utc(b.ended_at),
            b.outcome.as_str(),
            b.held_ms / 1000,
            b.paused_ms / 1000,
        ));
    }
    for s in spans {
        out.push_str(&format!(
            "screen_time,{},,{},,,\r\n",
            iso_utc(s.start),
            iso_utc(s.end)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::BreakOutcome;

    #[test]
    fn dates_are_iso_utc() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(iso_utc(1_797_593_667_651), "2026-12-18T11:34:27Z");
    }

    #[test]
    fn rows_have_the_header_columns() {
        let b = BreakRow {
            due_at: 0,
            shown_at: None,
            ended_at: 20_000,
            outcome: BreakOutcome::Missed,
            held_ms: 5_500,
            paused_ms: 0,
        };
        let text = csv(
            &[b],
            &[SpanRec {
                start: 0,
                end: 60_000,
            }],
        );
        let lines: Vec<&str> = text.split("\r\n").filter(|l| !l.is_empty()).collect();
        assert_eq!(lines.len(), 3);
        let cols = HEADER.split(',').count();
        assert!(lines.iter().all(|l| l.split(',').count() == cols));
        assert_eq!(
            lines[1],
            "break,1970-01-01T00:00:00Z,,1970-01-01T00:00:20Z,missed,5,0"
        );
        assert_eq!(
            lines[2],
            "screen_time,1970-01-01T00:00:00Z,,1970-01-01T00:01:00Z,,,"
        );
    }
}
