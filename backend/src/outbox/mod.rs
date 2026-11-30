//! Reliable data-change tracking. Events are written with the data (same transaction) and
//! consumed by the worker. Because query caches are version-keyed, consumers only need to record that
//! the change was seen; they never have to invalidate anything by hand.

use crate::core::{App, ServiceResult};
use crate::repositories::outbox as repo;

pub use repo::emit;

/// Process up to `limit` pending events. Returns how many were handled.
pub async fn process_pending(app: &App, limit: i64) -> ServiceResult<usize> {
    let conn = app.db.conn().await?;
    let events = repo::pending(&conn, limit).await?;
    for e in &events {
        tracing::debug!("outbox {} {} owner={:?}", e.kind, e.topic, e.owner_id);
        repo::mark_processed(&conn, e.id, &app.clock.now_text()).await?;
    }
    Ok(events.len())
}
