//! Shared backend application functionality: the service context and the one error type.

mod error;

use std::sync::Arc;

use auth::Clock;
use configs::Settings;
use database::Db;
use query_engine::QueryEngine;

pub use error::{ServiceError, ServiceResult};

/// Everything a service needs. Holds no per-user state, so any instance can serve any request.
pub struct App {
    pub settings: Settings,
    pub db: Db,
    pub clock: Clock,
    pub engine: QueryEngine,
    /// Hash of a random password, verified when a user name does not exist so timing stays equal.
    pub dummy_hash: String,
}

impl App {
    /// Readiness: the database answers.
    pub async fn ping(&self) -> bool {
        match self.db.conn().await {
            Ok(c) => database::scalar_i64(&c, "SELECT 1", ()).await.is_ok(),
            Err(_) => false,
        }
    }

    pub async fn open(settings: Settings) -> ServiceResult<Arc<App>> {
        settings.validate().map_err(|e| ServiceError::Internal(e.to_string()))?;
        std::fs::create_dir_all(&settings.data_dir).map_err(|e| ServiceError::Internal(e.to_string()))?;
        let db = Db::open(&settings.db_path()).await?;
        db.migrate().await?;
        let dummy_hash = auth::hash_password(auth::new_session_token()).await?;
        Ok(Arc::new(App { settings, db, clock: Clock::default(), engine: QueryEngine::new(crate::modules::registry()), dummy_hash }))
    }
}
