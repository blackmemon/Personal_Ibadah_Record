//! Per-address request limits by route class. Counters live in this process; sign-in lock-outs
//! (which must survive restarts and be shared) are stored in the database instead.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::router::RateClass;

pub const WINDOW: Duration = Duration::from_secs(60);

pub fn limit(class: RateClass) -> u32 {
    match class {
        RateClass::Auth => 30,
        RateClass::Read => 900,
        RateClass::Write => 300,
        RateClass::Heavy => 30,
    }
}

#[derive(Default)]
pub struct Limiter {
    windows: Mutex<HashMap<(String, RateClass), (Instant, u32)>>,
    /// Overrides for tests.
    max_override: Mutex<Option<u32>>,
}

impl Limiter {
    pub fn set_max_for_tests(&self, max: Option<u32>) {
        if let Ok(mut m) = self.max_override.lock() {
            *m = max;
        }
    }

    /// `Ok` or the number of seconds to wait.
    pub fn check(&self, ip: &str, class: RateClass) -> Result<(), u64> {
        let max = self.max_override.lock().ok().and_then(|m| *m).unwrap_or_else(|| limit(class));
        let Ok(mut map) = self.windows.lock() else { return Ok(()) };
        let now = Instant::now();
        if map.len() > 10_000 {
            map.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
        }
        let entry = map.entry((ip.to_string(), class)).or_insert((now, 0));
        if now.duration_since(entry.0) >= WINDOW {
            *entry = (now, 0);
        }
        entry.1 += 1;
        if entry.1 > max {
            Err(WINDOW.saturating_sub(now.duration_since(entry.0)).as_secs().max(1))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_the_limit_per_address_and_class() {
        let l = Limiter::default();
        l.set_max_for_tests(Some(3));
        for _ in 0..3 {
            assert!(l.check("1.1.1.1", RateClass::Auth).is_ok());
        }
        assert!(l.check("1.1.1.1", RateClass::Auth).is_err());
        assert!(l.check("2.2.2.2", RateClass::Auth).is_ok(), "another address is unaffected");
        assert!(l.check("1.1.1.1", RateClass::Read).is_ok(), "another class is unaffected");
    }
}
