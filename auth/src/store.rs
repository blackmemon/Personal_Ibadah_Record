//! Credential data: users, TOTP secrets, recovery codes, failed sign-ins.

use database::{params, scalar_i64, Connection, DbError, Row};
use shared::modules::users::{Role, UserView};

use crate::error::{AuthError, AuthResult};

/// A user with the fields only the auth layer may see.
pub struct UserRow {
    pub view: UserView,
    pub password_hash: String,
    pub totp_secret: Option<String>,
}

pub struct Credentials;

pub const USER_COLUMNS: &str = "id, username, password_hash, role, active, totp_secret, totp_enabled, row_version, created_at, last_login_at";

pub fn user_from_row(row: &Row) -> AuthResult<UserRow> {
    let role_text: String = row.get(3).map_err(DbError::from)?;
    Ok(UserRow {
        password_hash: row.get(2).map_err(DbError::from)?,
        totp_secret: row.get(5).map_err(DbError::from)?,
        view: UserView {
            id: row.get(0).map_err(DbError::from)?,
            username: row.get(1).map_err(DbError::from)?,
            role: Role::parse(&role_text).ok_or_else(|| AuthError::Internal("stored role is invalid".into()))?,
            active: row.get::<i64>(4).map_err(DbError::from)? == 1,
            mfa_enabled: row.get::<i64>(6).map_err(DbError::from)? == 1,
            row_version: row.get(7).map_err(DbError::from)?,
            created_at: row.get(8).map_err(DbError::from)?,
            last_login_at: row.get(9).map_err(DbError::from)?,
        },
    })
}

pub async fn count(conn: &Connection) -> AuthResult<i64> {
    Ok(scalar_i64(conn, "SELECT COUNT(*) FROM users", ()).await?)
}

pub async fn count_active_admins(conn: &Connection) -> AuthResult<i64> {
    Ok(scalar_i64(conn, "SELECT COUNT(*) FROM users WHERE role = 'admin' AND active = 1", ()).await?)
}

pub async fn find_by_name(conn: &Connection, username: &str) -> AuthResult<Option<UserRow>> {
    let mut rows = conn.query(&format!("SELECT {USER_COLUMNS} FROM users WHERE username = ?1"), params![username]).await.map_err(DbError::from)?;
    match rows.next().await.map_err(DbError::from)? {
        Some(row) => Ok(Some(user_from_row(&row)?)),
        None => Ok(None),
    }
}

pub async fn find_by_id(conn: &Connection, id: i64) -> AuthResult<Option<UserRow>> {
    let mut rows = conn.query(&format!("SELECT {USER_COLUMNS} FROM users WHERE id = ?1"), params![id]).await.map_err(DbError::from)?;
    match rows.next().await.map_err(DbError::from)? {
        Some(row) => Ok(Some(user_from_row(&row)?)),
        None => Ok(None),
    }
}

/// Create the very first user as administrator in ONE statement, so two parallel set-ups cannot both win.
pub async fn create_first_admin(conn: &Connection, username: &str, hash: &str, now: &str) -> AuthResult<Option<i64>> {
    let changed = conn
        .execute(
            "INSERT INTO users (username, password_hash, role, active, created_at, updated_at)
             SELECT ?1, ?2, 'admin', 1, ?3, ?3 WHERE NOT EXISTS (SELECT 1 FROM users)",
            params![username, hash, now],
        )
        .await
        .map_err(DbError::from)?;
    Ok((changed == 1).then(|| conn.last_insert_rowid()))
}

pub async fn create_user(conn: &Connection, username: &str, hash: &str, role: Role, now: &str) -> AuthResult<i64> {
    conn.execute(
        "INSERT INTO users (username, password_hash, role, active, created_at, updated_at)
         VALUES (?1, ?2, ?3, 1, ?4, ?4)",
        params![username, hash, role.as_str(), now],
    )
    .await
    .map_err(DbError::from)?;
    Ok(conn.last_insert_rowid())
}

pub async fn set_password(conn: &Connection, id: i64, hash: &str, now: &str) -> AuthResult<()> {
    conn.execute("UPDATE users SET password_hash = ?1, updated_at = ?2, row_version = row_version + 1 WHERE id = ?3", params![hash, now, id])
        .await
        .map_err(DbError::from)?;
    Ok(())
}

pub async fn touch_login(conn: &Connection, id: i64, now: &str) -> AuthResult<()> {
    conn.execute("UPDATE users SET last_login_at = ?1 WHERE id = ?2", params![now, id]).await.map_err(DbError::from)?;
    Ok(())
}

// ----- TOTP and recovery codes -----

pub async fn set_totp_secret(conn: &Connection, id: i64, secret: &str, now: &str) -> AuthResult<()> {
    conn.execute("UPDATE users SET totp_secret = ?1, totp_enabled = 0, updated_at = ?2, row_version = row_version + 1 WHERE id = ?3", params![secret, now, id])
        .await
        .map_err(DbError::from)?;
    Ok(())
}

pub async fn enable_totp(conn: &Connection, id: i64, now: &str) -> AuthResult<()> {
    conn.execute("UPDATE users SET totp_enabled = 1, updated_at = ?1, row_version = row_version + 1 WHERE id = ?2", params![now, id])
        .await
        .map_err(DbError::from)?;
    Ok(())
}

pub async fn disable_totp(conn: &Connection, id: i64, now: &str) -> AuthResult<()> {
    let tx = conn.transaction().await.map_err(DbError::from)?;
    tx.execute("UPDATE users SET totp_secret = NULL, totp_enabled = 0, updated_at = ?1, row_version = row_version + 1 WHERE id = ?2", params![now, id])
        .await
        .map_err(DbError::from)?;
    tx.execute("DELETE FROM recovery_codes WHERE user_id = ?1", params![id]).await.map_err(DbError::from)?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(())
}

/// Replace all recovery codes of a person with new ones (only hashes are stored).
pub async fn replace_recovery_codes(conn: &Connection, id: i64, hashes: &[String]) -> AuthResult<()> {
    let tx = conn.transaction().await.map_err(DbError::from)?;
    tx.execute("DELETE FROM recovery_codes WHERE user_id = ?1", params![id]).await.map_err(DbError::from)?;
    for h in hashes {
        tx.execute("INSERT INTO recovery_codes (user_id, code_hash) VALUES (?1, ?2)", params![id, h.as_str()]).await.map_err(DbError::from)?;
    }
    tx.commit().await.map_err(DbError::from)?;
    Ok(())
}

pub async fn unused_recovery_codes(conn: &Connection, id: i64) -> AuthResult<i64> {
    Ok(scalar_i64(conn, "SELECT COUNT(*) FROM recovery_codes WHERE user_id = ?1 AND used_at IS NULL", params![id]).await?)
}

/// Mark a recovery code as used. True when it matched an unused code.
pub async fn use_recovery_code(conn: &Connection, id: i64, hash: &str, now: &str) -> AuthResult<bool> {
    let changed = conn
        .execute("UPDATE recovery_codes SET used_at = ?1 WHERE user_id = ?2 AND code_hash = ?3 AND used_at IS NULL", params![now, id, hash])
        .await
        .map_err(DbError::from)?;
    Ok(changed == 1)
}

// ----- failed sign-ins (progressive lock-out) -----

pub async fn record_failed_login(conn: &Connection, username: &str, now: &str) -> AuthResult<()> {
    conn.execute("INSERT INTO login_attempts (username, at) VALUES (?1, ?2)", params![username, now]).await.map_err(DbError::from)?;
    Ok(())
}

pub async fn failed_logins_since(conn: &Connection, username: &str, since: &str) -> AuthResult<i64> {
    Ok(scalar_i64(conn, "SELECT COUNT(*) FROM login_attempts WHERE username = ?1 AND at >= ?2", params![username, since]).await?)
}

pub async fn clear_failed_logins(conn: &Connection, username: &str) -> AuthResult<()> {
    conn.execute("DELETE FROM login_attempts WHERE username = ?1", params![username]).await.map_err(DbError::from)?;
    Ok(())
}

pub async fn purge_old_attempts(conn: &Connection, before: &str) -> AuthResult<()> {
    conn.execute("DELETE FROM login_attempts WHERE at < ?1", params![before]).await.map_err(DbError::from)?;
    Ok(())
}
