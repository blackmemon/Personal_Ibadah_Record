//! In-process query cache. Keys include the data version, so a write makes old entries unreachable
//! without any invalidation message (the version is bumped in the same transaction as the write).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use database::{params, scalar_i64, Connection, DbError};
use shared::query::QueryResponse;

pub struct QueryCache {
    entries: Mutex<HashMap<String, (Instant, QueryResponse)>>,
    ttl: Duration,
    max_entries: usize,
}

impl Default for QueryCache {
    fn default() -> Self {
        Self::new(Duration::from_secs(30), 500)
    }
}

impl QueryCache {
    pub fn new(ttl: Duration, max_entries: usize) -> Self {
        Self { entries: Mutex::new(HashMap::new()), ttl, max_entries }
    }

    pub fn get(&self, key: &str) -> Option<QueryResponse> {
        let mut map = self.entries.lock().ok()?;
        match map.get(key) {
            Some((at, v)) if at.elapsed() < self.ttl => Some(v.clone()),
            Some(_) => {
                map.remove(key);
                None
            }
            None => None,
        }
    }

    pub fn put(&self, key: String, value: QueryResponse) {
        if let Ok(mut map) = self.entries.lock() {
            if map.len() >= self.max_entries {
                let ttl = self.ttl;
                map.retain(|_, (at, _)| at.elapsed() < ttl);
                if map.len() >= self.max_entries {
                    map.clear();
                }
            }
            map.insert(key, (Instant::now(), value));
        }
    }

    /// Drop everything (used after a restore).
    pub fn clear(&self) {
        if let Ok(mut map) = self.entries.lock() {
            map.clear();
        }
    }

    pub fn len(&self) -> usize {
        self.entries.lock().map(|m| m.len()).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

pub async fn data_version(conn: &Connection, module: &str, owner: i64) -> Result<i64, DbError> {
    scalar_i64(conn, "SELECT COALESCE((SELECT version FROM data_versions WHERE module = ?1 AND owner_id = ?2), 0)", params![module, owner]).await
}

/// Call inside the transaction that changes the data. Also bumps the global key (owner 0).
pub async fn bump_version(conn: &Connection, module: &str, owner: i64) -> Result<(), DbError> {
    for o in if owner == 0 { vec![0] } else { vec![owner, 0] } {
        conn.execute(
            "INSERT INTO data_versions (module, owner_id, version) VALUES (?1, ?2, 1)
             ON CONFLICT(module, owner_id) DO UPDATE SET version = version + 1",
            params![module, o],
        )
        .await
        .map_err(DbError::from)?;
    }
    Ok(())
}
