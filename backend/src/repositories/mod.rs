//! The only place that writes SQL for application data (reads for lists go through the query engine).

pub mod audit;
pub mod change_log;
pub mod idempotency;
pub mod jobs;
pub mod outbox;
pub mod prayers;
pub mod sadaqah;
pub mod settings;
pub mod users;

use chrono::NaiveDate;

use crate::core::{ServiceError, ServiceResult};

pub(crate) fn parse_date(text: &str) -> ServiceResult<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| ServiceError::Internal(format!("stored date is invalid: {text}")))
}
