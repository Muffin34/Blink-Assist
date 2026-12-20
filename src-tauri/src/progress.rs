//! Streaks and badges ("Specs grows with you"), worked out from the stored history each time
//! they are asked for, so there is one source of truth and deleting history resets them.
//! Pure, so the rules are tested without a database.

use serde::Serialize;

use crate::stats::DayTotals;

/// Days with fewer breaks due than this are skipped: they neither count nor break a streak.
pub const MIN_DUE: u32 = 3;

/// Monday is 0, Sunday 6.
pub type Weekday = u8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    /// Good days in a row, up to today.
    pub current: u32,
    /// The longest run in the history.
    pub best: u32,
    /// This week's free miss has been used to keep the current streak going.
    pub bandaged: bool,
}

/// The weekday of each day, oldest first, given the weekday of the last one.
pub fn weekdays(n: usize, last: Weekday) -> Vec<Weekday> {
    (0..n)
        .map(|i| ((usize::from(last) + 7 * n - (n - 1 - i)) % 7) as Weekday)
        .collect()
}

/// The local weekday (Monday 0) of the local day that holds `wall` (UTC ms).
pub fn weekday_at(wall: u64, offset_ms: i64) -> Weekday {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let local_day = (wall as i64 + offset_ms).div_euclid(DAY);
    // 1 January 1970 was a Thursday.
    ((local_day + 3).rem_euclid(7)) as Weekday
}

/// Streaks with one free miss per calendar week (Monday to Sunday). `days` are consecutive,
/// oldest first, the last being today, which only counts once it is good.
pub fn streak(days: &[DayTotals], wd: &[Weekday]) -> Streak {
    let mut s = Streak::default();
    let mut free_used = false;
    // The free miss was spent on the run that is still going.
    let mut in_run = false;
    let last = days.len().saturating_sub(1);
    for (i, d) in days.iter().enumerate() {
        if wd.get(i) == Some(&0) {
            free_used = false;
            in_run = false;
        }
        if d.due < MIN_DUE {
            continue;
        }
        if d.is_good() {
            s.current += 1;
            s.best = s.best.max(s.current);
        } else if i == last {
            // Today is not over yet.
        } else if s.current > 0 && !free_used {
            free_used = true;
            in_run = true;
        } else {
            s.current = 0;
            in_run = false;
        }
    }
    s.bandaged = in_run && s.current > 0;
    s
}

/// Every badge, in the order the Specs page shows them. Titles and descriptions live in
/// `src/lib/progress.ts`.
pub const BADGES: [&str; 14] = [
    "first-blink",
    "warming-up",
    "week-one",
    "two-weeks",
    "eye-monk",
    "golden-gaze",
    "night-owl",
    "zero-skips-monday",
    "early-bird",
    "flawless",
    "comeback",
    "weekend-warrior",
    "hundred-club",
    "blink-lord",
];

/// The badges earned, in `BADGES` order.
pub fn badges(days: &[DayTotals], wd: &[Weekday], best: u32) -> Vec<&'static str> {
    let taken: u32 = days.iter().map(|d| d.taken).sum();
    let late: u32 = days.iter().map(|d| d.late_taken).sum();
    let early: u32 = days.iter().map(|d| d.early_taken).sum();
    let counted = |d: &DayTotals| d.due >= MIN_DUE;
    let perfect = |d: &DayTotals| counted(d) && d.taken == d.due;
    let on = |i: usize, w: &[Weekday]| wd.get(i).is_some_and(|x| w.contains(x));
    let comeback = days
        .windows(2)
        .any(|p| counted(&p[0]) && !p[0].is_good() && counted(&p[1]) && p[1].is_good());
    let earned = |id: &str| match id {
        "first-blink" => taken >= 1,
        "warming-up" => best >= 3,
        "week-one" => best >= 7,
        "two-weeks" => best >= 14,
        "eye-monk" => best >= 30,
        "golden-gaze" => best >= 100,
        "night-owl" => late >= 5,
        "zero-skips-monday" => days
            .iter()
            .enumerate()
            .any(|(i, d)| on(i, &[0]) && perfect(d)),
        "early-bird" => early >= 5,
        "flawless" => days.iter().any(|d| d.due >= 10 && d.taken == d.due),
        "comeback" => comeback,
        "weekend-warrior" => days
            .iter()
            .enumerate()
            .any(|(i, d)| on(i, &[5, 6]) && counted(d) && d.is_good()),
        "hundred-club" => taken >= 100,
        "blink-lord" => taken >= 1000,
        _ => false,
    };
    BADGES.iter().copied().filter(|id| earned(id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(taken: u32, due: u32) -> DayTotals {
        DayTotals {
            taken,
            due,
            ..DayTotals::default()
        }
    }
    const GOOD: (u32, u32) = (4, 4);
    const BAD: (u32, u32) = (1, 4);
    const SHORT: (u32, u32) = (0, 2);

    /// Days starting on a Monday.
    fn run(days: &[(u32, u32)]) -> Streak {
        let d: Vec<_> = days.iter().map(|&(t, n)| day(t, n)).collect();
        let last = ((days.len() - 1) % 7) as Weekday;
        streak(&d, &weekdays(d.len(), last))
    }

    #[test]
    fn weekdays_count_back_from_today() {
        assert_eq!(weekdays(3, 1), vec![6, 0, 1]);
        assert_eq!(weekdays(1, 4), vec![4]);
        assert!(weekdays(0, 2).is_empty());
        // 2026-12-21 00:30 UTC is still Sunday the 20th in New York (UTC-5).
        let wall = 1_797_813_000_000;
        assert_eq!(weekday_at(wall, 0), 0);
        assert_eq!(weekday_at(wall, -5 * 3_600_000), 6);
    }

    #[test]
    fn three_in_four_breaks_make_a_good_day() {
        assert_eq!(run(&[GOOD, GOOD, (3, 4)]).current, 3);
        assert_eq!(run(&[GOOD, GOOD, GOOD, (2, 4), (0, 0)]).current, 3);
    }

    #[test]
    fn short_days_are_skipped_not_failed() {
        let s = run(&[GOOD, SHORT, (0, 0), GOOD]);
        assert_eq!((s.current, s.best, s.bandaged), (2, 2, false));
    }

    #[test]
    fn one_bad_day_a_week_is_forgiven_with_a_bandage() {
        let s = run(&[GOOD, BAD, GOOD]);
        assert_eq!((s.current, s.bandaged), (2, true));
        // A second bad day in the same week ends it.
        let s = run(&[GOOD, BAD, GOOD, BAD, GOOD, GOOD]);
        assert_eq!((s.current, s.best), (2, 2));
        assert!(!s.bandaged);
    }

    #[test]
    fn the_free_miss_comes_back_on_monday() {
        // Bad on Tuesday, then bad again the next Tuesday: both forgiven.
        let days = [GOOD, BAD, GOOD, GOOD, GOOD, GOOD, GOOD, GOOD, BAD, GOOD];
        let s = run(&days);
        assert_eq!((s.current, s.best, s.bandaged), (8, 8, true));
        // A bad day with nothing to protect does not use up the week's free miss.
        let s = run(&[BAD, GOOD, BAD, GOOD]);
        assert_eq!((s.current, s.bandaged), (2, true));
    }

    #[test]
    fn today_only_counts_once_it_is_good() {
        assert_eq!(run(&[GOOD, GOOD, BAD]).current, 2);
        assert!(!run(&[GOOD, GOOD, BAD]).bandaged);
        assert_eq!(run(&[GOOD, GOOD, GOOD]).current, 3);
    }

    #[test]
    fn no_history_means_no_streak_and_no_badges() {
        assert_eq!(streak(&[], &[]), Streak::default());
        assert!(badges(&[], &[], 0).is_empty());
        let days = vec![DayTotals::default(); 30];
        assert!(badges(&days, &weekdays(30, 2), 0).is_empty());
    }

    #[test]
    fn badges_follow_the_history() {
        // Monday perfect, Tuesday bad, Wednesday good: zero skips Monday and a comeback.
        let mut days = vec![day(4, 4), day(1, 4), day(3, 4)];
        days[0].late_taken = 5;
        days[2].early_taken = 5;
        let wd = weekdays(3, 2);
        let b = badges(&days, &wd, 3);
        assert_eq!(
            b,
            [
                "first-blink",
                "warming-up",
                "night-owl",
                "zero-skips-monday",
                "early-bird",
                "comeback"
            ]
        );
        // Saturday, good: weekend warrior. A day of ten, all taken: flawless.
        let b = badges(&[day(10, 10)], &[5], 1);
        assert!(b.contains(&"weekend-warrior") && b.contains(&"flawless"));
        let lots = vec![day(40, 40); 30];
        let b = badges(&lots, &weekdays(30, 6), 120);
        for id in ["golden-gaze", "hundred-club", "blink-lord", "eye-monk"] {
            assert!(b.contains(&id), "{id}");
        }
    }
}
