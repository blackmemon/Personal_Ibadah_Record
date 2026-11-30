//! Saved searches and filters. Running one re-checks permissions, because it goes through the engine.

use auth::Actor;
use database::{params, scalar_i64, Connection, DbError};
use shared::query::{QueryRequest, SavedQuery};
use shared::time::to_rfc3339;

use crate::core::QueryEngine;
use crate::error::{QueryError, QueryResult};

pub const MAX_PER_PERSON: i64 = 100;

impl QueryEngine {
    pub async fn save_query(&self, conn: &Connection, actor: &Actor, module: &str, name: &str, req: &QueryRequest) -> QueryResult<SavedQuery> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(QueryError::invalid("name", "name must be 1 to 80 characters"));
        }
        // the request must be valid for this module and this person
        self.validate(actor, module, req)?;
        if scalar_i64(conn, "SELECT COUNT(*) FROM saved_queries WHERE user_id = ?1", params![actor.user_id.0]).await? >= MAX_PER_PERSON {
            return Err(QueryError::invalid("name", "too many saved queries"));
        }
        let json = serde_json::to_string(req).map_err(|_| QueryError::invalid("request", "could not be stored"))?;
        let now = to_rfc3339(chrono::Utc::now());
        conn.execute(
            "INSERT INTO saved_queries (user_id, module, name, request_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![actor.user_id.0, module, name, json.as_str(), now.as_str()],
        )
        .await
        .map_err(|e| match DbError::from(e) {
            DbError::Duplicate => QueryError::Duplicate,
            other => QueryError::Db(other),
        })?;
        let id = conn.last_insert_rowid();
        Ok(SavedQuery {
            id,
            module: module.to_string(),
            name: name.to_string(),
            request: serde_json::to_value(req).unwrap_or_default(),
            created_at: now,
            row_version: 1,
        })
    }

    pub async fn list_saved(&self, conn: &Connection, actor: &Actor, module: &str) -> QueryResult<Vec<SavedQuery>> {
        let m = self.registry().get(module)?;
        crate::permissions::require_module(actor, m)?;
        let mut rows = conn
            .query(
                "SELECT id, module, name, request_json, created_at, row_version FROM saved_queries
                 WHERE user_id = ?1 AND module = ?2 ORDER BY name",
                params![actor.user_id.0, module],
            )
            .await?;
        let mut out = Vec::new();
        while let Some(r) = rows.next().await? {
            out.push(SavedQuery {
                id: r.get(0)?,
                module: r.get(1)?,
                name: r.get(2)?,
                request: serde_json::from_str(&r.get::<String>(3)?).unwrap_or_default(),
                created_at: r.get(4)?,
                row_version: r.get(5)?,
            });
        }
        Ok(out)
    }

    pub async fn delete_saved(&self, conn: &Connection, actor: &Actor, id: i64) -> QueryResult<()> {
        let n = conn.execute("DELETE FROM saved_queries WHERE id = ?1 AND user_id = ?2", params![id, actor.user_id.0]).await?;
        if n == 0 {
            Err(QueryError::NotFound)
        } else {
            Ok(())
        }
    }
}
