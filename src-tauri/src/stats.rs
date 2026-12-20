//! Day totals derived from the stored rows (SPEC.md 6). Pure, so the rules are tested
//! without a database.

use crate::recorder::BreakOutcome;
use crate::scheduler::MIN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakRec {
    pub due_at: u64,
    pub ended_at: u64,
    pub outcome: BreakOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanRec {
    pub start: u64,
    pub end: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DayTotals {
    pub taken: u32,
    /// Breaks that came due and ended: taken, skipped or missed. A snooze is not counted on
    /// its own, because the same break comes back and ends one of those ways.
    pub due: u32,
    pub screen_ms: u64,
    pub longest_stretch_ms: u64,
    /// Breaks skipped with the Skip button.
    pub skipped: u32,
    /// Breaks taken that were due at 22:00 or later (local time).
    pub late_taken: u32,
    /// Breaks taken that were due before 08:00.
    pub early_taken: u32,
}

impl DayTotals {
    pub fn screen_minutes(&self) -> u32 {
        (self.screen_ms / MIN) as u32
    }
    pub fn longest_stretch_minutes(&self) -> u32 {
        (self.longest_stretch_ms / MIN) as u32
    }
}

/// Totals for `[day_start, day_end)`. Stretches that cross midnight are cut at the edges.
pub fn day_totals(
    day_start: u64,
    day_end: u64,
    breaks: &[BreakRec],
    spans: &[SpanRec],
) -> DayTotals {
    let in_day = |t: u64| t >= day_start && t < day_end;
    let mut totals = DayTotals::default();
    for b in breaks.iter().filter(|b| in_day(b.due_at)) {
        match b.outcome {
            BreakOutcome::Taken => {
                totals.taken += 1;
                totals.due += 1;
                let minute = (b.due_at - day_start) / MIN;
                if minute >= 22 * 60 {
                    totals.late_taken += 1;
                } else if minute < 8 * 60 {
                    totals.early_taken += 1;
                }
            }
            BreakOutcome::Skipped => {
                totals.due += 1;
                totals.skipped += 1;
            }
            BreakOutcome::Missed => totals.due += 1,
            BreakOutcome::Snoozed => {}
        }
    }

    let mut cuts: Vec<u64> = breaks
        .iter()
        .filter(|b| b.outcome == BreakOutcome::Taken)
        .map(|b| b.ended_at)
        .collect();
    cuts.sort_unstable();

    for s in spans {
        let (start, end) = (s.start.max(day_start), s.end.min(day_end));
        if end <= start {
            continue;
        }
        totals.screen_ms += end - start;
        // Longest piece of this stretch between taken breaks. Stepping away also ends a
        // stretch, because each stretch of activity is its own row.
        let mut from = start;
        for &c in cuts.iter().filter(|&&c| c > start && c < end) {
            totals.longest_stretch_ms = totals.longest_stretch_ms.max(c - from);
            from = c;
        }
        totals.longest_stretch_ms = totals.longest_stretch_ms.max(end - from);
    }
    totals
}

pub const DAY_MS: u64 = 24 * 60 * MIN;
const HOUR_MS: u64 = 60 * MIN;

/// Screen time in each local hour of the day (by the clock, so daylight-saving days land in
/// the right hours), summed over the days between the first and last of `starts`.
/// `offset` gives the local time's offset from UTC at an instant.
pub fn screen_by_hour(starts: &[u64], spans: &[SpanRec], offset: impl Fn(u64) -> i64) -> [u64; 24] {
    let mut hours = [0u64; 24];
    let (Some(&start), Some(&end)) = (starts.first(), starts.last()) else {
        return hours;
    };
    for s in spans {
        let (mut a, b) = (s.start.max(start), s.end.min(end));
        while a < b {
            let local = (a as i64 + offset(a)).rem_euclid(DAY_MS as i64) as u64;
            let h = local / HOUR_MS;
            let next = (a + (HOUR_MS - local % HOUR_MS)).min(b);
            hours[h as usize] += next - a;
            a = next;
        }
    }
    hours
}

impl DayTotals {
    /// A good day for the eyes: three in four breaks taken, or better (SPEC.md 4).
    pub fn is_good(&self) -> bool {
        self.due > 0 && self.taken * 4 >= self.due * 3
    }
}

/// Totals for each day between consecutive `starts` (local midnights, oldest first, the
/// last being the end of today), so a daylight-saving change gives a 23 or 25 hour day.
/// `breaks` and `spans` must be sorted by start time, as the store returns them.
pub fn per_day(starts: &[u64], breaks: &[BreakRec], spans: &[SpanRec]) -> Vec<DayTotals> {
    starts
        .windows(2)
        .map(|w| {
            let (start, end) = (w[0], w[1]);
            // A day only needs its own breaks, and the day before's for cutting stretches.
            let lo = breaks.partition_point(|b| b.due_at < start.saturating_sub(DAY_MS));
            let hi = breaks.partition_point(|b| b.due_at < end);
            // Stretches never overlap, so sorted by start they are sorted by end too.
            let first = spans.partition_point(|s| s.end <= start);
            let last = spans.partition_point(|s| s.start < end);
            day_totals(start, end, &breaks[lo..hi], &spans[first..last.max(first)])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 24 * 60 * MIN;
    const D0: u64 = 1_800_000_000_000 - (1_800_000_000_000 % DAY);

    fn b(at_min: u64, outcome: BreakOutcome) -> BreakRec {
        BreakRec {
            due_at: D0 + at_min * MIN,
            ended_at: D0 + at_min * MIN,
            outcome,
        }
    }
    fn s(from_min: u64, to_min: u64) -> SpanRec {
        SpanRec {
            start: D0 + from_min * MIN,
            end: D0 + to_min * MIN,
        }
    }

    #[test]
    fn counts_taken_out_of_due_and_ignores_snoozes() {
        use BreakOutcome::*;
        let breaks = [
            b(60, Taken),
            b(80, Snoozed),
            b(85, Taken),
            b(105, Skipped),
            b(125, Missed),
        ];
        let t = day_totals(D0, D0 + DAY, &breaks, &[]);
        assert_eq!((t.taken, t.due), (2, 4));
    }

    #[test]
    fn screen_time_sums_stretches_and_cuts_at_midnight() {
        let spans = [
            s(60, 120),
            s(180, 190),
            SpanRec {
                start: D0 - 30 * MIN,
                end: D0 + 15 * MIN,
            },
        ];
        let t = day_totals(D0, D0 + DAY, &[], &spans);
        assert_eq!(t.screen_minutes(), 60 + 10 + 15);
        let yesterday = day_totals(D0 - DAY, D0, &[], &spans);
        assert_eq!(yesterday.screen_minutes(), 30);
    }

    #[test]
    fn longest_stretch_is_split_by_taken_breaks_only() {
        use BreakOutcome::*;
        let spans = [s(0, 100)];
        // Taken at 20 and 70, skipped at 45: pieces 20, 50, 30.
        let breaks = [b(20, Taken), b(45, Skipped), b(70, Taken)];
        let t = day_totals(D0, D0 + DAY, &breaks, &spans);
        assert_eq!(t.longest_stretch_minutes(), 50);
    }

    #[test]
    fn stepping_away_ends_a_stretch() {
        let t = day_totals(D0, D0 + DAY, &[], &[s(0, 30), s(35, 60)]);
        assert_eq!(t.longest_stretch_minutes(), 30);
    }

    #[test]
    fn breaks_outside_the_day_do_not_count() {
        let t = day_totals(D0, D0 + DAY, &[b(24 * 60 + 5, BreakOutcome::Taken)], &[]);
        assert_eq!(t, DayTotals::default());
    }

    #[test]
    fn skips_and_late_and_early_breaks_are_counted() {
        let t = day_totals(
            D0,
            D0 + DAY,
            &[
                b(7 * 60 + 59, BreakOutcome::Taken),
                b(8 * 60, BreakOutcome::Taken),
                b(12 * 60, BreakOutcome::Skipped),
                b(13 * 60, BreakOutcome::Missed),
                b(22 * 60, BreakOutcome::Taken),
                b(23 * 60, BreakOutcome::Skipped),
            ],
            &[],
        );
        assert_eq!((t.taken, t.due, t.skipped), (3, 6, 2));
        assert_eq!((t.early_taken, t.late_taken), (1, 1));
    }

    #[test]
    fn screen_time_is_split_into_hours() {
        let spans = [
            SpanRec {
                start: D0 + 9 * 60 * MIN + 30 * MIN,
                end: D0 + 11 * 60 * MIN,
            },
            SpanRec {
                start: D0 + DAY + 9 * 60 * MIN,
                end: D0 + DAY + 9 * 60 * MIN + 10 * MIN,
            },
            // Runs past the last midnight: only the part inside the days counts.
            SpanRec {
                start: D0 + 2 * DAY - 5 * MIN,
                end: D0 + 2 * DAY + 60 * MIN,
            },
        ];
        let h = screen_by_hour(&[D0, D0 + DAY, D0 + 2 * DAY], &spans, |_| 0);
        assert_eq!(h[9], 40 * MIN);
        assert_eq!(h[10], 60 * MIN);
        assert_eq!(h[23], 5 * MIN);
        assert_eq!(h.iter().sum::<u64>(), 105 * MIN);
        // Spring forward at 02:00: from then on the clock is an hour ahead, so a stretch
        // at 09:00 by the clock is 8 hours after midnight.
        let hour = 60 * MIN;
        let change = D0 + 2 * hour;
        let dst = |t: u64| if t >= change { hour as i64 } else { 0 };
        let nine = vec![SpanRec {
            start: D0 + 8 * hour,
            end: D0 + 8 * hour + 30 * MIN,
        }];
        let h = screen_by_hour(&[D0, D0 + DAY - hour], &nine, dst);
        assert_eq!(h[9], 30 * MIN);
        assert_eq!(h[8], 0);
    }

    fn totals(taken: u32, due: u32) -> DayTotals {
        DayTotals {
            taken,
            due,
            ..DayTotals::default()
        }
    }

    #[test]
    fn three_in_four_is_a_good_day() {
        assert!(totals(3, 4).is_good());
        assert!(!totals(2, 4).is_good());
        assert!(!totals(0, 0).is_good());
    }

    #[test]
    fn per_day_splits_rows_by_day() {
        let b = |due: u64, outcome| BreakRec {
            due_at: due,
            ended_at: due + 20_000,
            outcome,
        };
        let breaks = [
            b(DAY_MS + 1_000, BreakOutcome::Taken),
            b(2 * DAY_MS + 1_000, BreakOutcome::Skipped),
            b(2 * DAY_MS + 9_000, BreakOutcome::Taken),
        ];
        let spans = [SpanRec {
            start: 2 * DAY_MS - 10 * MIN,
            end: 2 * DAY_MS + 10 * MIN,
        }];
        let days = per_day(&[0, DAY_MS, 2 * DAY_MS, 3 * DAY_MS], &breaks, &spans);
        assert_eq!(days.len(), 3);
        assert_eq!((days[0].taken, days[0].due), (0, 0));
        assert_eq!((days[1].taken, days[1].due), (1, 1));
        assert_eq!((days[2].taken, days[2].due), (1, 2));
        assert_eq!(days[1].screen_ms, 10 * MIN);
        assert_eq!(days[2].screen_ms, 10 * MIN);
    }

    #[test]
    fn per_day_follows_uneven_days() {
        let breaks = [BreakRec {
            due_at: DAY_MS + 30 * MIN,
            ended_at: DAY_MS + 31 * MIN,
            outcome: BreakOutcome::Taken,
        }];
        // A 25-hour first day (clocks went back) holds a break 30 minutes past 24 hours.
        let days = per_day(&[0, DAY_MS + 60 * MIN, 2 * DAY_MS + 60 * MIN], &breaks, &[]);
        assert_eq!((days[0].due, days[1].due), (1, 0));
    }
}
