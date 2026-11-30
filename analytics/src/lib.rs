//! Pure analytics over rows. The backend fetches rows through the Universal Data Query Engine
//! (same permissions and filters as the grids) and these functions turn them into metrics.
//! There is no second analytical store: the owner chose Turso only (docs/adr/0002).

use std::collections::HashSet;

use chrono::{Datelike, Duration, NaiveDate};
use shared::modules::dashboard::{Overview, PrayerStat, SadaqahSummary, YearTrend};
use shared::modules::prayers::{Prayer, PrayerRecord};
use shared::modules::sadaqah::SadaqahRecord;

fn is_tracked(r: &PrayerRecord, today: NaiveDate, future_planning: bool) -> bool {
    future_planning || r.date <= today
}

/// Sorted years that have at least one tracked record.
pub fn tracked_years(records: &[PrayerRecord], today: NaiveDate, future_planning: bool) -> Vec<i32> {
    let mut years: Vec<i32> = records.iter().filter(|r| is_tracked(r, today, future_planning)).map(|r| r.date.year()).collect();
    years.sort_unstable();
    years.dedup();
    years
}

/// Completion numbers for the given rows (the caller applies any year filter).
pub fn overview(records: &[PrayerRecord], today: NaiveDate, future_planning: bool) -> Overview {
    let tracked: Vec<&PrayerRecord> = records.iter().filter(|r| is_tracked(r, today, future_planning)).collect();
    let days = tracked.len() as u32;
    let per_prayer: Vec<PrayerStat> = Prayer::ALL
        .iter()
        .map(|&prayer| {
            let completed = tracked.iter().filter(|r| r.done(prayer)).count() as u32;
            PrayerStat { prayer, completed, remaining: days - completed, percent: if days == 0 { 0.0 } else { completed as f64 / days as f64 * 100.0 } }
        })
        .collect();
    let total_possible = days * 5;
    let total_logged: u32 = per_prayer.iter().map(|s| s.completed).sum();
    let total_remaining = total_possible - total_logged;
    let pct = |n: u32| if total_possible == 0 { 0.0 } else { n as f64 / total_possible as f64 * 100.0 };
    let strongest = if days == 0 {
        None
    } else {
        // highest percentage; ties go to the earlier prayer in the fixed order
        let mut best = per_prayer[0];
        for s in per_prayer.iter().skip(1) {
            if s.percent > best.percent {
                best = *s;
            }
        }
        Some((best.prayer, best.percent))
    };
    Overview {
        tracked_days: days,
        total_possible,
        total_logged,
        total_remaining,
        logged_percent: pct(total_logged),
        remaining_percent: pct(total_remaining),
        average_percent: per_prayer.iter().map(|s| s.percent).sum::<f64>() / 5.0,
        strongest,
        per_prayer,
        earliest: records.iter().map(|r| r.date).min(),
        latest: tracked.iter().map(|r| r.date).max(),
        missing_days: missing_dates(records, today, future_planning).len() as u32,
    }
}

/// Calendar days between the earliest stored date and the latest tracked date that have no record.
pub fn missing_dates(records: &[PrayerRecord], today: NaiveDate, future_planning: bool) -> Vec<NaiveDate> {
    let Some(first) = records.iter().map(|r| r.date).min() else {
        return Vec::new();
    };
    let Some(last) = records.iter().filter(|r| is_tracked(r, today, future_planning)).map(|r| r.date).max() else {
        return Vec::new();
    };
    if last < first || (last - first).num_days() > 40_000 {
        return Vec::new();
    }
    let present: HashSet<NaiveDate> = records.iter().map(|r| r.date).collect();
    let mut out = Vec::new();
    let mut day = first;
    while day <= last {
        if !present.contains(&day) {
            out.push(day);
        }
        day += Duration::days(1);
    }
    out
}

/// Completed-prayer counts per year, oldest year first.
pub fn yearly_trend(records: &[PrayerRecord], today: NaiveDate, future_planning: bool) -> Vec<YearTrend> {
    tracked_years(records, today, future_planning)
        .into_iter()
        .map(|year| {
            let mut counts = [0u32; 5];
            for r in records.iter().filter(|r| is_tracked(r, today, future_planning) && r.date.year() == year) {
                for p in Prayer::ALL {
                    if r.done(p) {
                        counts[p.index()] += 1;
                    }
                }
            }
            YearTrend { year, counts }
        })
        .collect()
}

/// Which date the daily summary opens on: today if it has a record, else the earliest incomplete
/// tracked day, else the first stored day, else today.
pub fn initial_summary_date(records: &[PrayerRecord], today: NaiveDate, future_planning: bool) -> NaiveDate {
    let tracked: Vec<&PrayerRecord> = records.iter().filter(|r| is_tracked(r, today, future_planning)).collect();
    if tracked.iter().any(|r| r.date == today) {
        return today;
    }
    if let Some(d) = tracked.iter().filter(|r| !r.is_complete()).map(|r| r.date).min() {
        return d;
    }
    tracked.iter().map(|r| r.date).min().unwrap_or(today)
}

pub fn sadaqah_years(records: &[SadaqahRecord]) -> Vec<i32> {
    let mut years: Vec<i32> = records.iter().map(|r| r.month.year()).collect();
    years.sort_unstable_by(|a, b| b.cmp(a));
    years.dedup();
    years
}

pub fn sadaqah_summary(records: &[SadaqahRecord]) -> SadaqahSummary {
    let months = records.len() as u32;
    let planned_so_far: i64 = records.iter().map(|r| r.planned_sadaqah).sum();
    let average_salary = if months == 0 { 0.0 } else { records.iter().map(|r| r.salary as f64).sum::<f64>() / months as f64 };
    let rated: Vec<f64> = records.iter().filter_map(|r| r.sadaqah_rate).collect();
    let average_rate = if rated.is_empty() { 0.0 } else { rated.iter().sum::<f64>() / rated.len() as f64 };
    let projected = average_salary * 12.0;
    SadaqahSummary {
        months,
        paid_months: records.iter().filter(|r| r.is_paid()).count() as u32,
        planned_so_far,
        average_salary,
        average_rate,
        projected_annual_salary: projected,
        annual_sadaqah: (projected * average_rate).round() as i64,
        first_month: records.iter().map(|r| r.month).min(),
        last_month: records.iter().map(|r| r.month).max(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn rec(date: NaiveDate, flags: [bool; 5]) -> PrayerRecord {
        let mut r = PrayerRecord::new(date);
        for (p, f) in Prayer::ALL.iter().zip(flags) {
            r.set(*p, f);
        }
        r
    }

    fn today() -> NaiveDate {
        d(2026, 11, 28)
    }

    fn sample() -> Vec<PrayerRecord> {
        vec![
            rec(d(2025, 12, 30), [true; 5]),
            rec(d(2025, 12, 31), [true, false, true, false, true]),
            rec(d(2026, 1, 1), [false; 5]),
            rec(d(2026, 1, 3), [true, true, true, true, false]),
            rec(d(2026, 12, 25), [true; 5]), // future
        ]
    }

    #[test]
    fn overview_skips_future_unless_planning() {
        let o = overview(&sample(), today(), false);
        assert_eq!((o.tracked_days, o.total_possible, o.total_logged, o.total_remaining), (4, 20, 12, 8));
        assert!((o.logged_percent - 60.0).abs() < 1e-9 && (o.average_percent - 60.0).abs() < 1e-9);
        assert_eq!(o.per_prayer[0].completed, 3);
        assert_eq!((o.earliest, o.latest), (Some(d(2025, 12, 30)), Some(d(2026, 1, 3))));
        assert_eq!(o.missing_days, 1);
        let all = overview(&sample(), today(), true);
        assert_eq!((all.tracked_days, all.latest), (5, Some(d(2026, 12, 25))));
    }

    #[test]
    fn strongest_prayer_tie_goes_to_fixed_order() {
        assert_eq!(overview(&sample(), today(), false).strongest.map(|s| s.0), Some(Prayer::Fajr));
        let only_isha = vec![rec(d(2026, 1, 1), [false, false, false, false, true])];
        assert_eq!(overview(&only_isha, today(), false).strongest.map(|s| s.0), Some(Prayer::Isha));
    }

    #[test]
    fn empty_is_all_zero() {
        let o = overview(&[], today(), false);
        assert_eq!((o.tracked_days, o.total_possible, o.missing_days), (0, 0, 0));
        assert_eq!((o.strongest, o.earliest, o.latest, o.average_percent), (None, None, None, 0.0));
    }

    #[test]
    fn missing_days_and_years() {
        assert_eq!(missing_dates(&sample(), today(), false), vec![d(2026, 1, 2)]);
        assert_eq!(tracked_years(&sample(), today(), false), vec![2025, 2026]);
    }

    #[test]
    fn yearly_trend_groups() {
        let t = yearly_trend(&sample(), today(), false);
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].year, t[0].counts), (2025, [2, 1, 2, 1, 2]));
        assert_eq!((t[1].year, t[1].counts), (2026, [1, 1, 1, 1, 0]));
    }

    #[test]
    fn summary_date_priority() {
        assert_eq!(initial_summary_date(&sample(), today(), false), d(2025, 12, 31));
        let mut with_today = sample();
        with_today.push(rec(today(), [true; 5]));
        assert_eq!(initial_summary_date(&with_today, today(), false), today());
        let full = vec![rec(d(2026, 1, 1), [true; 5]), rec(d(2026, 1, 2), [true; 5])];
        assert_eq!(initial_summary_date(&full, today(), false), d(2026, 1, 1));
        assert_eq!(initial_summary_date(&[], today(), false), today());
    }

    fn sad(month: NaiveDate, salary: i64, rate: Option<f64>, planned: i64, paid: bool) -> SadaqahRecord {
        SadaqahRecord { id: 0, month, salary, sadaqah_rate: rate, planned_sadaqah: planned, payment_date: paid.then_some(month), notes: None, row_version: 1 }
    }

    #[test]
    fn sadaqah_matches_the_original_formula() {
        let recs = vec![
            sad(d(2026, 9, 1), 100_000, Some(0.02), 2_000, true),
            sad(d(2026, 10, 1), 120_000, Some(0.03), 3_600, false),
            sad(d(2026, 11, 1), 110_000, None, 0, false),
        ];
        let s = sadaqah_summary(&recs);
        assert_eq!((s.months, s.paid_months, s.planned_so_far), (3, 1, 5_600));
        assert!((s.average_rate - 0.025).abs() < 1e-9); // the unrated month is excluded
        assert_eq!(s.annual_sadaqah, 33_000);
        let none = sadaqah_summary(&[sad(d(2026, 9, 1), 100, None, 0, false)]);
        assert_eq!(none.annual_sadaqah, 0);
        assert_eq!(sadaqah_summary(&[]).months, 0);
        assert_eq!(sadaqah_years(&recs), vec![2026]);
    }
}
