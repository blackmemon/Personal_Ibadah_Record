use database::{params, Connection};

use crate::core::ServiceResult;

pub struct Event {
    pub id: i64,
    pub kind: String,
    pub topic: String,
    pub owner_id: Option<i64>,
    pub payload: String,
}

/// Written in the SAME transaction as the data change (reliable event tracking).
pub async fn emit(conn: &Connection, at: &str, kind: &str, topic: &str, owner_id: Option<i64>, payload: &str) -> ServiceResult<()> {
    conn.execute("INSERT INTO outbox (at, kind, topic, owner_id, payload) VALUES (?1, ?2, ?3, ?4, ?5)", params![at, kind, topic, owner_id, payload]).await?;
    Ok(())
}

pub async fn pending(conn: &Connection, limit: i64) -> ServiceResult<Vec<Event>> {
    let mut rows = conn.query("SELECT id, kind, topic, owner_id, payload FROM outbox WHERE processed_at IS NULL ORDER BY id LIMIT ?1", params![limit]).await?;
    let mut out = Vec::new();
    while let Some(r) = rows.next().await? {
        out.push(Event { id: r.get(0)?, kind: r.get(1)?, topic: r.get(2)?, owner_id: r.get(3)?, payload: r.get(4)? });
    }
    Ok(out)
}

pub async fn mark_processed(conn: &Connection, id: i64, now: &str) -> ServiceResult<()> {
    conn.execute("UPDATE outbox SET processed_at = ?1 WHERE id = ?2", params![now, id]).await?;
    Ok(())
}

pub async fn backlog(conn: &Connection) -> ServiceResult<i64> {
    Ok(database::scalar_i64(conn, "SELECT COUNT(*) FROM outbox WHERE processed_at IS NULL", ()).await?)
}
