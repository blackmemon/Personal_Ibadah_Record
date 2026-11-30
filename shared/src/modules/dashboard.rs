//! Results of the registered dashboard metrics. They are computed by the backend, never in the browser.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use super::prayers::Prayer;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrayerStat {
    pub prayer: Prayer,
    pub completed: u32,
    pub remaining: u32,
    pub percent: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Overview {
    pub tracked_days: u32,
    pub total_possible: u32,
    pub total_logged: u32,
    pub total_remaining: u32,
    pub logged_percent: f64,
    pub remaining_percent: f64,
    pub average_percent: f64,
    pub strongest: Option<(Prayer, f64)>,
    pub per_prayer: Vec<PrayerStat>,
    pub earliest: Option<NaiveDate>,
    pub latest: Option<NaiveDate>,
    pub missing_days: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct YearTrend {
    pub year: i32,
    /// Completed days per prayer, in the fixed prayer order.
    pub counts: [u32; 5],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SadaqahSummary {
    pub months: u32,
    pub paid_months: u32,
    pub planned_so_far: i64,
    pub average_salary: f64,
    pub average_rate: f64,
    pub projected_annual_salary: f64,
    pub annual_sadaqah: i64,
    pub first_month: Option<NaiveDate>,
    pub last_month: Option<NaiveDate>,
}

/// Metric ids registered by the modules.
pub mod metric {
    pub const OVERVIEW: &str = "overview";
    pub const YEARLY_TREND: &str = "yearly_trend";
    pub const YEARS: &str = "years";
    pub const SUMMARY_DATE: &str = "summary_date";
    pub const SADAQAH_SUMMARY: &str = "sadaqah_summary";
    pub const MISSING_DATES: &str = "missing_dates";
    pub const USERS_BY_ROLE: &str = "users_by_role";
}
