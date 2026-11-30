use std::fmt;

use chrono::{Datelike, NaiveDate};

use shared::modules::prayers::PrayerInput;
use shared::modules::sadaqah::SadaqahInput;

pub const MAX_NOTES_CHARS: usize = 500;
pub const MAX_MONEY: i64 = 1_000_000_000_000;

/// A user-facing validation failure tied to one input field.
#[derive(Clone, Debug, PartialEq)]
pub struct ValidationError {
    pub field: String,
    pub message: String,
}

impl ValidationError {
    pub fn new(field: &str, message: impl Into<String>) -> Self {
        Self { field: field.to_string(), message: message.into() }
    }
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ValidationError {}

pub fn min_date() -> NaiveDate {
    NaiveDate::from_ymd_opt(1900, 1, 1).expect("valid date")
}

pub fn max_date() -> NaiveDate {
    NaiveDate::from_ymd_opt(2200, 12, 31).expect("valid date")
}

pub fn first_of_month(date: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(date.year(), date.month(), 1).expect("first of month is valid")
}

fn check_date_range(field: &str, date: NaiveDate) -> Result<(), ValidationError> {
    if date < min_date() || date > max_date() {
        return Err(ValidationError::new(field, "Date must be between 1900 and 2200."));
    }
    Ok(())
}

/// Trim notes, turn blank into `None`, and reject over-long or control-character text.
pub fn clean_notes(notes: &Option<String>) -> Result<Option<String>, ValidationError> {
    let Some(text) = notes else {
        return Ok(None);
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MAX_NOTES_CHARS {
        return Err(ValidationError::new("notes", format!("Notes can be at most {MAX_NOTES_CHARS} characters.")));
    }
    if trimmed.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err(ValidationError::new("notes", "Notes contain characters that are not allowed."));
    }
    Ok(Some(trimmed.to_string()))
}

/// Validate and normalise a prayer record in place.
pub fn validate_prayer(record: &mut PrayerInput, today: NaiveDate, future_planning: bool) -> Result<(), ValidationError> {
    check_date_range("date", record.date)?;
    if record.date > today && !future_planning {
        return Err(ValidationError::new("date", "Future dates need \"Allow future planning\" to be turned on in Settings."));
    }
    record.notes = clean_notes(&record.notes)?;
    Ok(())
}

/// Validate and normalise a sadaqah record in place (month becomes the first of the month).
pub fn validate_sadaqah(record: &mut SadaqahInput) -> Result<(), ValidationError> {
    check_date_range("month", record.month)?;
    record.month = first_of_month(record.month);
    if record.salary < 0 || record.salary > MAX_MONEY {
        return Err(ValidationError::new("salary", "Salary must be zero or greater."));
    }
    if record.planned_sadaqah < 0 || record.planned_sadaqah > MAX_MONEY {
        return Err(ValidationError::new("planned_sadaqah", "Planned sadaqah must be zero or greater."));
    }
    if let Some(rate) = record.sadaqah_rate {
        if !rate.is_finite() || !(0.0..=1.0).contains(&rate) {
            return Err(ValidationError::new("sadaqah_rate", "Sadaqah rate must be between 0% and 100%."));
        }
    }
    if let Some(paid) = record.payment_date {
        check_date_range("payment_date", paid)?;
        if paid < record.month {
            return Err(ValidationError::new("payment_date", "Payment date cannot be before the start of the month."));
        }
    }
    record.notes = clean_notes(&record.notes)?;
    Ok(())
}

/// Suggested planned sadaqah for a salary and rate (rounded to whole units).
pub fn suggested_planned(salary: i64, rate: Option<f64>) -> i64 {
    match rate {
        Some(r) if r.is_finite() && r >= 0.0 => (salary as f64 * r).round() as i64,
        _ => 0,
    }
}

pub fn validate_username(name: &str) -> Result<String, ValidationError> {
    let n = name.trim().to_lowercase();
    if n.len() < 3 || n.len() > 32 {
        return Err(ValidationError::new("username", "Username must be 3 to 32 characters."));
    }
    if !n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-')) {
        return Err(ValidationError::new("username", "Use only letters, numbers, dot, dash or underscore."));
    }
    Ok(n)
}

pub fn validate_password(password: &str) -> Result<(), ValidationError> {
    let len = password.chars().count();
    if len < 10 {
        return Err(ValidationError::new("password", "Password must be at least 10 characters."));
    }
    if len > 128 {
        return Err(ValidationError::new("password", "Password can be at most 128 characters."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn sad(month: NaiveDate) -> SadaqahInput {
        SadaqahInput { month, salary: 100_000, sadaqah_rate: Some(0.025), planned_sadaqah: 2_500, payment_date: None, notes: None }
    }

    #[test]
    fn prayer_future_date_needs_setting() {
        let mut r = PrayerInput::blank(d(2026, 12, 1));
        assert_eq!(validate_prayer(&mut r, d(2026, 11, 28), false).unwrap_err().field, "date");
        assert!(validate_prayer(&mut r, d(2026, 11, 28), true).is_ok());
    }

    #[test]
    fn prayer_notes_are_cleaned() {
        let mut r = PrayerInput::blank(d(2026, 11, 1));
        r.notes = Some("   ".into());
        validate_prayer(&mut r, d(2026, 11, 28), false).unwrap();
        assert_eq!(r.notes, None);
        r.notes = Some("  felt good  ".into());
        validate_prayer(&mut r, d(2026, 11, 28), false).unwrap();
        assert_eq!(r.notes.as_deref(), Some("felt good"));
        r.notes = Some("x".repeat(501));
        assert!(validate_prayer(&mut r, d(2026, 11, 28), false).is_err());
        r.notes = Some("bad\u{0007}".into());
        assert!(validate_prayer(&mut r, d(2026, 11, 28), false).is_err());
    }

    #[test]
    fn prayer_date_range() {
        let mut r = PrayerInput::blank(d(1850, 1, 1));
        assert!(validate_prayer(&mut r, d(2026, 11, 28), true).is_err());
    }

    #[test]
    fn sadaqah_month_is_normalised() {
        let mut r = sad(d(2026, 11, 17));
        validate_sadaqah(&mut r).unwrap();
        assert_eq!(r.month, d(2026, 11, 1));
    }

    #[test]
    fn sadaqah_rejects_bad_values() {
        let mut r = sad(d(2026, 11, 1));
        r.salary = -1;
        assert_eq!(validate_sadaqah(&mut r).unwrap_err().field, "salary");
        let mut r = sad(d(2026, 11, 1));
        r.planned_sadaqah = -5;
        assert_eq!(validate_sadaqah(&mut r).unwrap_err().field, "planned_sadaqah");
        for bad in [-0.1, 1.5, f64::NAN, f64::INFINITY] {
            let mut r = sad(d(2026, 11, 1));
            r.sadaqah_rate = Some(bad);
            assert_eq!(validate_sadaqah(&mut r).unwrap_err().field, "sadaqah_rate");
        }
        let mut r = sad(d(2026, 11, 1));
        r.payment_date = Some(d(2026, 10, 31));
        assert_eq!(validate_sadaqah(&mut r).unwrap_err().field, "payment_date");
        let mut r = sad(d(2026, 11, 1));
        r.payment_date = Some(d(2026, 11, 1));
        assert!(validate_sadaqah(&mut r).is_ok());
    }

    #[test]
    fn rate_boundaries_are_allowed() {
        for ok in [0.0, 1.0] {
            let mut r = sad(d(2026, 11, 1));
            r.sadaqah_rate = Some(ok);
            assert!(validate_sadaqah(&mut r).is_ok());
        }
    }

    #[test]
    fn suggested_planned_rounds() {
        assert_eq!(suggested_planned(100_000, Some(0.025)), 2_500);
        assert_eq!(suggested_planned(333, Some(0.025)), 8);
        assert_eq!(suggested_planned(100, None), 0);
        assert_eq!(suggested_planned(100, Some(f64::NAN)), 0);
    }

    #[test]
    fn username_rules() {
        assert_eq!(validate_username("  Memon.01 ").unwrap(), "memon.01");
        assert!(validate_username("ab").is_err());
        assert!(validate_username("has space").is_err());
        assert!(validate_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn password_rules() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("long enough pw").is_ok());
        assert!(validate_password(&"a".repeat(129)).is_err());
    }
}
