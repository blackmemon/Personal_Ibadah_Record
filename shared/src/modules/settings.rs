use serde::{Deserialize, Serialize};

use super::calendar::WeekStart;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// `None` means "All years".
    pub default_view_year: Option<i32>,
    pub week_starts_on: WeekStart,
    pub future_planning_enabled: bool,
    pub currency_symbol: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { default_view_year: None, week_starts_on: WeekStart::Sunday, future_planning_enabled: false, currency_symbol: "Rs".to_string() }
    }
}

/// Read-only security facts shown on the Security tab. The two fixed rules are not editable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SecurityInfo {
    pub idle_timeout_secs: u64,
    pub session_hard_limit_secs: u64,
    pub max_login_failures: u32,
    pub lockout_secs: u64,
    pub data_retention: String,
}
