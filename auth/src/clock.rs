use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use shared::time::to_rfc3339;

/// UTC clock with an adjustable offset so tests can move time forward.
#[derive(Debug, Default)]
pub struct Clock {
    offset_secs: AtomicI64,
}

impl Clock {
    pub fn now(&self) -> DateTime<Utc> {
        Utc::now() + Duration::seconds(self.offset_secs.load(Ordering::Relaxed))
    }

    pub fn advance(&self, secs: i64) {
        self.offset_secs.fetch_add(secs, Ordering::Relaxed);
    }

    pub fn now_text(&self) -> String {
        to_rfc3339(self.now())
    }

    /// Latest "today" that exists anywhere on Earth (UTC+14 is one day ahead of UTC at most).
    pub fn latest_possible_today(&self) -> NaiveDate {
        self.now().date_naive() + Duration::days(1)
    }
}
