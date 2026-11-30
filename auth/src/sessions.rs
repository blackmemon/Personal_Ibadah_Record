//! Server-side sessions: 24-hour hard limit, idle timeout, rotation at login, revocation.

use chrono::Duration;
use configs::Settings;
use database::{params, Connection, DbError};
use shared::modules::users::{Role, UserView};
use shared::time::{parse_rfc3339, to_rfc3339};

use crate::clock::Clock;
use crate::csrf::new_csrf_token;
use crate::error::{AuthError, AuthResult};
use crate::tokens::{hash_token, new_session_token};

/// A live session with its user.
#[derive(Clone, Debug)]
pub struct Session {
    pub id: i64,
    pub user: UserView,
    pub csrf_token: String,
    /// The password was accepted but the second step is still missing.
    pub mfa_pending: bool,
    pub idle_expires_at: String,
    pub hard_expires_at: String,
}

/// Create a new session (a new token every time: rotation at login). Returns the cookie token.
pub async fn create(conn: &Connection, settings: &Settings, clock: &Clock, user_id: i64, mfa_pending: bool) -> AuthResult<(String, String, String)> {
    let token = new_session_token();
    let csrf = new_csrf_token();
    let now = clock.now();
    let expires = now + Duration::seconds(settings.session_max_secs as i64);
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, csrf_token, mfa_pending, created_at, last_seen_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)",
        params![hash_token(&token), user_id, csrf.as_str(), mfa_pending as i64, to_rfc3339(now), to_rfc3339(expires)],
    )
    .await
    .map_err(DbError::from)?;
    Ok((token, csrf, to_rfc3339(expires)))
}

/// Check a cookie token: hard expiry, idle timeout, user still active. Extends the idle window.
pub async fn authenticate(conn: &Connection, settings: &Settings, clock: &Clock, token: &str) -> AuthResult<Session> {
    let mut rows = conn
        .query(
            "SELECT s.id, s.csrf_token, s.mfa_pending, s.last_seen_at, s.expires_at,
                    u.id, u.username, u.role, u.active, u.totp_enabled, u.row_version, u.created_at, u.last_login_at
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1 AND s.revoked = 0 AND u.active = 1",
            params![hash_token(token)],
        )
        .await
        .map_err(DbError::from)?;
    let Some(row) = rows.next().await.map_err(DbError::from)? else {
        return Err(AuthError::NotAuthenticated);
    };
    let g = |e: database::SqlError| AuthError::Db(DbError::from(e));
    let id: i64 = row.get(0).map_err(g)?;
    let last_seen: String = row.get(3).map_err(g)?;
    let expires: String = row.get(4).map_err(g)?;
    let role_text: String = row.get(7).map_err(g)?;
    let session = Session {
        id,
        csrf_token: row.get(1).map_err(g)?,
        mfa_pending: row.get::<i64>(2).map_err(g)? == 1,
        idle_expires_at: String::new(),
        hard_expires_at: expires.clone(),
        user: UserView {
            id: row.get(5).map_err(g)?,
            username: row.get(6).map_err(g)?,
            role: Role::parse(&role_text).ok_or_else(|| AuthError::Internal("stored role is invalid".into()))?,
            active: true,
            mfa_enabled: row.get::<i64>(9).map_err(g)? == 1,
            row_version: row.get(10).map_err(g)?,
            created_at: row.get(11).map_err(g)?,
            last_login_at: row.get(12).map_err(g)?,
        },
    };
    let now = clock.now();
    let expired = parse_rfc3339(&expires).is_none_or(|e| now >= e);
    let idle = parse_rfc3339(&last_seen).is_none_or(|l| now - l > Duration::seconds(settings.idle_timeout_secs as i64));
    if expired || idle {
        revoke(conn, id).await?;
        return Err(AuthError::NotAuthenticated);
    }
    conn.execute("UPDATE sessions SET last_seen_at = ?1 WHERE id = ?2", params![to_rfc3339(now), id]).await.map_err(DbError::from)?;
    let idle_expires = (now + Duration::seconds(settings.idle_timeout_secs as i64)).min(parse_rfc3339(&expires).unwrap_or(now));
    Ok(Session { idle_expires_at: to_rfc3339(idle_expires), ..session })
}

pub async fn clear_mfa_pending(conn: &Connection, id: i64) -> AuthResult<()> {
    conn.execute("UPDATE sessions SET mfa_pending = 0 WHERE id = ?1", params![id]).await.map_err(DbError::from)?;
    Ok(())
}

pub async fn revoke(conn: &Connection, id: i64) -> AuthResult<()> {
    conn.execute("UPDATE sessions SET revoked = 1 WHERE id = ?1", params![id]).await.map_err(DbError::from)?;
    Ok(())
}

/// Revoke by cookie token (used to rotate: the old session dies when a new one is created).
pub async fn revoke_token(conn: &Connection, token: &str) -> AuthResult<()> {
    conn.execute("UPDATE sessions SET revoked = 1 WHERE token_hash = ?1", params![hash_token(token)]).await.map_err(DbError::from)?;
    Ok(())
}

pub async fn revoke_all_for_user(conn: &Connection, user_id: i64) -> AuthResult<()> {
    conn.execute("UPDATE sessions SET revoked = 1 WHERE user_id = ?1", params![user_id]).await.map_err(DbError::from)?;
    Ok(())
}

/// Revoke every session of a person except one (used after a password change).
pub async fn revoke_others(conn: &Connection, user_id: i64, keep: i64) -> AuthResult<()> {
    conn.execute("UPDATE sessions SET revoked = 1 WHERE user_id = ?1 AND id != ?2", params![user_id, keep]).await.map_err(DbError::from)?;
    Ok(())
}

/// Delete sessions that can never be valid again.
pub async fn purge_dead(conn: &Connection, now: &str) -> AuthResult<()> {
    conn.execute("DELETE FROM sessions WHERE revoked = 1 OR expires_at < ?1", params![now]).await.map_err(DbError::from)?;
    Ok(())
}

/// Session cookie value for `Set-Cookie`.
pub fn cookie(settings: &Settings, token: &str) -> String {
    let mut c = format!("{}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}", settings.cookie_name(), settings.session_max_secs);
    if settings.secure_cookies {
        c.push_str("; Secure");
    }
    c
}

pub fn clear_cookie(settings: &Settings) -> String {
    let mut c = format!("{}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0", settings.cookie_name());
    if settings.secure_cookies {
        c.push_str("; Secure");
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_flags() {
        let mut s = Settings::new("d".into(), "w".into());
        let c = cookie(&s, "tok");
        assert!(c.starts_with("ibadah_session=tok;") && c.contains("HttpOnly") && c.contains("SameSite=Strict"));
        assert!(c.contains("Max-Age=86400") && !c.contains("Secure"));
        s.secure_cookies = true;
        assert!(cookie(&s, "tok").starts_with("__Host-ibadah_session=tok;"));
        assert!(cookie(&s, "tok").ends_with("; Secure"));
        assert!(clear_cookie(&s).contains("Max-Age=0"));
    }
}
