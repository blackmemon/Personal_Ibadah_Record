//! The worker process.
//!
//! * **Startup:** opens the same database as the gateway (running pending migrations), then runs one
//!   housekeeping pass at once.
//! * **Communication:** only through the database (the `jobs` ledger and the `outbox`). There is no
//!   direct channel to the gateway, so either process can restart at any time.
//! * **Failure recovery:** an error in one cycle is logged and retried with growing waits (up to a
//!   minute); a job that fails is marked `failed`, one that hangs is marked `timed_out` by the
//!   housekeeping pass. Nothing is ever reported as succeeded unless it was.
//! * **Shutdown:** on Ctrl+C or when the shutdown channel fires, the current cycle finishes and the
//!   loop ends.

use std::sync::Arc;
use std::time::{Duration, Instant};

use backend::App;
use tokio::sync::watch;

#[derive(Clone, Copy, Debug)]
pub struct Intervals {
    /// How often the job queue is polled.
    pub poll: Duration,
    /// How often housekeeping (backups, purges, outbox) runs.
    pub tick: Duration,
    /// Longest wait after repeated failures.
    pub max_backoff: Duration,
}

impl Default for Intervals {
    fn default() -> Self {
        Self { poll: Duration::from_secs(2), tick: Duration::from_secs(60), max_backoff: Duration::from_secs(60) }
    }
}

/// One pass: run queued jobs, and housekeeping when it is due. Returns the number of jobs run.
pub async fn cycle(app: &App, last_tick: &mut Option<Instant>, every: Duration) -> Result<usize, backend::ServiceError> {
    let ran = backend::jobs::run_pending(app).await?;
    if last_tick.is_none_or(|t| t.elapsed() >= every) {
        backend::jobs::tick(app).await?;
        *last_tick = Some(Instant::now());
    }
    Ok(ran)
}

/// Loop until `shutdown` changes to `true`.
pub async fn run_until(app: Arc<App>, mut shutdown: watch::Receiver<bool>, intervals: Intervals) {
    let mut last_tick = None;
    let mut failures = 0u32;
    loop {
        let wait = match cycle(&app, &mut last_tick, intervals.tick).await {
            Ok(_) => {
                failures = 0;
                intervals.poll
            }
            Err(e) => {
                failures += 1;
                tracing::error!("worker cycle failed ({failures} in a row): {e}");
                (intervals.poll * 2u32.saturating_pow(failures.min(8))).min(intervals.max_backoff)
            }
        };
        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
        }
    }
    tracing::info!("worker stopped");
}
