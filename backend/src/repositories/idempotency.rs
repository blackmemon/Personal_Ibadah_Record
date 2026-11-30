use database::{params, Connection};

use crate::core::ServiceResult;

pub struct Stored {
    pub request_hash: String,
    pub status: i64,
    pub body: String,
}

pub async fn find(conn: &Connection, user_id: i64, operation: &str, key: &str) -> ServiceResult<Option<Stored>> {
    let mut rows = conn
        .query(
            "SELECT request_hash, response_status, response_body FROM idempotency_keys WHERE user_id = ?1 AND operation = ?2 AND key = ?3",
            params![user_id, operation, key],
        )
        .await?;
    match rows.next().await? {
        Some(r) => Ok(Some(Stored { request_hash: r.get(0)?, status: r.get(1)?, body: r.get(2)? })),
        None => Ok(None),
    }
}

/// Claim a key. False when another request got there first (parallel duplicate).
pub async fn claim(conn: &Connection, user_id: i64, operation: &str, key: &str, hash: &str, now: &str) -> ServiceResult<bool> {
    let n = conn
        .execute(
            "INSERT OR IGNORE INTO idempotency_keys (user_id, operation, key, request_hash, response_status, response_body, created_at)
             VALUES (?1, ?2, ?3, ?4, 0, '', ?5)",
            params![user_id, operation, key, hash, now],
        )
        .await?;
    Ok(n == 1)
}

pub async fn finish(conn: &Connection, user_id: i64, operation: &str, key: &str, status: i64, body: &str) -> ServiceResult<()> {
    conn.execute(
        "UPDATE idempotency_keys SET response_status = ?1, response_body = ?2 WHERE user_id = ?3 AND operation = ?4 AND key = ?5",
        params![status, body, user_id, operation, key],
    )
    .await?;
    Ok(())
}

pub async fn release(conn: &Connection, user_id: i64, operation: &str, key: &str) -> ServiceResult<()> {
    conn.execute("DELETE FROM idempotency_keys WHERE user_id = ?1 AND operation = ?2 AND key = ?3 AND response_status = 0", params![user_id, operation, key])
        .await?;
    Ok(())
}

/// Keys are kept for a limited window only.
pub async fn purge_before(conn: &Connection, before: &str) -> ServiceResult<()> {
    conn.execute("DELETE FROM idempotency_keys WHERE created_at < ?1", params![before]).await?;
    Ok(())
}
