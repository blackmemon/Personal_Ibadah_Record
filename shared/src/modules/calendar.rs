use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

pub const MONTH_NAMES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WeekStart {
    #[default]
    Sunday,
    Monday,
}

impl WeekStart {
    pub fn as_str(self) -> &'static str {
        match self {
            WeekStart::Sunday => "sunday",
            WeekStart::Monday => "monday",
        }
    }

    pub fn parse(text: &str) -> Option<WeekStart> {
        match text.trim().to_ascii_lowercase().as_str() {
            "sunday" => Some(WeekStart::Sunday),
            "monday" => Some(WeekStart::Monday),
            _ => None,
        }
    }
}

pub fn weekday_labels(start: WeekStart) -> [&'static str; 7] {
    match start {
        WeekStart::Sunday => ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
        WeekStart::Monday => ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
    }
}

/// Cells of a month grid in whole weeks. `None` is a blank cell before or after the month.
pub fn month_grid(year: i32, month: u32, start: WeekStart) -> Vec<Option<NaiveDate>> {
    let Some(first) = NaiveDate::from_ymd_opt(year, month, 1) else {
        return Vec::new();
    };
    let lead = match start {
        WeekStart::Sunday => first.weekday().num_days_from_sunday(),
        WeekStart::Monday => first.weekday().num_days_from_monday(),
    } as usize;
    let mut cells: Vec<Option<NaiveDate>> = vec![None; lead];
    let mut day = first;
    while day.month() == month {
        cells.push(Some(day));
        match day.succ_opt() {
            Some(next) => day = next,
            None => break,
        }
    }
    while !cells.len().is_multiple_of(7) {
        cells.push(None);
    }
    cells
}

pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let index = year * 12 + (month as i32 - 1) + delta;
    (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grids_and_shifts() {
        let g = month_grid(2026, 11, WeekStart::Sunday);
        assert_eq!(g.len(), 35);
        assert_eq!(g[0], NaiveDate::from_ymd_opt(2026, 11, 1));
        assert_eq!(month_grid(2026, 11, WeekStart::Monday).len(), 42);
        assert_eq!(month_grid(2028, 2, WeekStart::Sunday).iter().flatten().count(), 29);
        assert!(month_grid(2026, 13, WeekStart::Sunday).is_empty());
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 3, -15), (2024, 12));
        assert_eq!(WeekStart::parse("Monday"), Some(WeekStart::Monday));
    }
}
