//! At-most-once effect per `Idempotency-Key` (never claims exactly-once).

use std::future::Future;

use auth::Actor;
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::core::{App, ServiceError, ServiceResult};
use crate::repositories::idempotency as repo;

pub fn hash_of<T: Serialize>(body: &T) -> String {
    let json = serde_json::to_string(body).unwrap_or_default();
    Sha256::digest(json.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Run `f` once per key. Same key and same body returns the stored answer; a different body is a conflict.
pub async fn run<T, F, Fut>(app: &App, actor: &Actor, operation: &str, key: Option<&str>, body_hash: String, f: F) -> ServiceResult<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = ServiceResult<T>>,
{
    let Some(key) = key else {
        return f().await;
    };
    if key.is_empty() || key.len() > 100 {
        return Err(ServiceError::validation("Idempotency-Key", "The key must be 1 to 100 characters."));
    }
    let conn = app.db.conn().await?;
    let uid = actor.user_id.0;
    if let Some(stored) = repo::find(&conn, uid, operation, key).await? {
        if stored.request_hash != body_hash {
            return Err(ServiceError::conflict("This Idempotency-Key was already used with a different request."));
        }
        if stored.status == 0 {
            return Err(ServiceError::conflict("The same request is still being processed."));
        }
        return serde_json::from_str(&stored.body).map_err(|e| ServiceError::Internal(e.to_string()));
    }
    if !repo::claim(&conn, uid, operation, key, &body_hash, &app.clock.now_text()).await? {
        return Err(ServiceError::conflict("The same request is still being processed."));
    }
    match f().await {
        Ok(value) => {
            let body = serde_json::to_string(&value).map_err(|e| ServiceError::Internal(e.to_string()))?;
            repo::finish(&conn, uid, operation, key, 200, &body).await?;
            Ok(value)
        }
        Err(e) => {
            // a failed attempt may be retried with the same key
            let _ = repo::release(&conn, uid, operation, key).await;
            Err(e)
        }
    }
}
