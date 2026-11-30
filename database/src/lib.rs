//! Turso / libSQL access (local file). Repositories live in `backend/`; this crate owns the
//! connection, the pragmas and the numbered migrations.

mod error;
mod migrations;

use std::path::Path;
use std::time::Duration;

use libsql::{Builder, Database};

pub use error::{DbError, DbResult};
pub use libsql::Error as SqlError;
pub use libsql::{params, params_from_iter, Connection, Row, Rows, Transaction, Value};
pub use migrations::{latest_version, MIGRATIONS};

pub struct Db {
    database: Database,
}

impl Db {
    pub async fn open(path: &Path) -> DbResult<Db> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| DbError::Io(e.to_string()))?;
        }
        let database = Builder::new_local(path).build().await?;
        let db = Db { database };
        let conn = db.conn().await?;
        // WAL gives safe concurrent reads while a write is running. The pragma returns a row.
        let mut rows = conn.query("PRAGMA journal_mode = WAL", ()).await?;
        let _ = rows.next().await?;
        Ok(db)
    }

    /// A fresh connection with foreign keys on and a busy timeout.
    pub async fn conn(&self) -> DbResult<Connection> {
        let conn = self.database.connect()?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA foreign_keys = ON;").await?;
        Ok(conn)
    }

    pub async fn migrate(&self) -> DbResult<()> {
        self.migrate_to(latest_version()).await
    }

    /// Apply every migration up to and including `target` that is not applied yet.
    pub async fn migrate_to(&self, target: i64) -> DbResult<()> {
        let conn = self.conn().await?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )
        .await?;
        let current = schema_version(&conn).await?;
        for (version, name, sql) in MIGRATIONS {
            if *version <= current || *version > target {
                continue;
            }
            let tx = conn.transaction().await?;
            tx.execute_batch(sql).await?;
            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                params![*version, *name, chrono::Utc::now().to_rfc3339()],
            )
            .await?;
            tx.commit().await?;
            tracing::info!("applied migration {version}: {name}");
        }
        Ok(())
    }

    pub async fn schema_version(&self) -> DbResult<i64> {
        schema_version(&self.conn().await?).await
    }
}

pub async fn schema_version(conn: &Connection) -> DbResult<i64> {
    scalar_i64(conn, "SELECT COALESCE(MAX(version), 0) FROM schema_migrations", ()).await
}

/// Read a single integer (for example `COUNT(*)`).
pub async fn scalar_i64(conn: &Connection, sql: &str, params: impl libsql::params::IntoParams) -> DbResult<i64> {
    let mut rows = conn.query(sql, params).await?;
    match rows.next().await? {
        Some(row) => Ok(row.get::<i64>(0)?),
        None => Err(DbError::Sql("query returned no row".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn fresh() -> (tempfile_dir::Dir, Db) {
        let dir = tempfile_dir::Dir::new();
        let db = Db::open(&dir.path().join("t.db")).await.unwrap();
        db.migrate().await.unwrap();
        (dir, db)
    }

    /// Minimal temp dir (no extra dependency).
    mod tempfile_dir {
        use std::path::{Path, PathBuf};

        pub struct Dir(PathBuf);

        impl Dir {
            pub fn new() -> Self {
                let p = std::env::temp_dir().join(format!("ibadah-db-{}-{}", std::process::id(), rand_suffix()));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn rand_suffix() -> u128 {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        }
    }

    #[tokio::test]
    async fn migrations_apply_once_and_are_idempotent() {
        let (_d, db) = fresh().await;
        assert_eq!(db.schema_version().await.unwrap(), latest_version());
        db.migrate().await.unwrap();
        let conn = db.conn().await.unwrap();
        assert_eq!(scalar_i64(&conn, "SELECT COUNT(*) FROM schema_migrations", ()).await.unwrap(), latest_version());
    }

    #[tokio::test]
    async fn audit_log_is_append_only() {
        let (_d, db) = fresh().await;
        let conn = db.conn().await.unwrap();
        conn.execute("INSERT INTO audit_log (at, event) VALUES ('t', 'e')", ()).await.unwrap();
        assert!(conn.execute("UPDATE audit_log SET event = 'x'", ()).await.is_err());
        assert!(conn.execute("DELETE FROM audit_log", ()).await.is_err());
        assert_eq!(scalar_i64(&conn, "SELECT COUNT(*) FROM audit_log", ()).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn constraints_hold() {
        let (_d, db) = fresh().await;
        let conn = db.conn().await.unwrap();
        conn.execute("INSERT INTO users (username,password_hash,role,created_at,updated_at) VALUES ('a','h','member','t','t')", ()).await.unwrap();
        let dup = conn
            .execute("INSERT INTO users (username,password_hash,role,created_at,updated_at) VALUES ('A','h','member','t','t')", ())
            .await
            .map_err(DbError::from);
        assert!(matches!(dup, Err(DbError::Duplicate)));
        let bad = conn
            .execute("INSERT INTO prayer_records (user_id,prayer_date,fajr,created_at,updated_at) VALUES (1,'2026-01-01',2,'t','t')", ())
            .await
            .map_err(DbError::from);
        assert!(matches!(bad, Err(DbError::Constraint(_))));
        let fk = conn
            .execute("INSERT INTO prayer_records (user_id,prayer_date,created_at,updated_at) VALUES (99,'2026-01-01','t','t')", ())
            .await
            .map_err(DbError::from);
        assert!(matches!(fk, Err(DbError::Constraint(_))));
    }
}
