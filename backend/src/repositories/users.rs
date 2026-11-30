//! User management queries (credentials themselves live in the `auth` crate).

use database::{params, Connection};
use shared::modules::users::Role;

use crate::core::ServiceResult;

pub async fn set_role(conn: &Connection, id: i64, expected: i64, role: Role, now: &str) -> ServiceResult<bool> {
    Ok(conn
        .execute(
            "UPDATE users SET role = ?1, updated_at = ?2, row_version = row_version + 1 WHERE id = ?3 AND row_version = ?4",
            params![role.as_str(), now, id, expected],
        )
        .await?
        == 1)
}

pub async fn set_active(conn: &Connection, id: i64, expected: i64, active: bool, now: &str) -> ServiceResult<bool> {
    Ok(conn
        .execute(
            "UPDATE users SET active = ?1, updated_at = ?2, row_version = row_version + 1 WHERE id = ?3 AND row_version = ?4",
            params![active as i64, now, id, expected],
        )
        .await?
        == 1)
}

/// Remove one person's data and anonymise the account (a personal-data request).
/// The row stays so audit lines keep a stable id.
pub async fn erase(conn: &Connection, id: i64, anon_name: &str, dead_hash: &str, now: &str) -> ServiceResult<()> {
    let tx = conn.transaction().await?;
    for sql in [
        "DELETE FROM prayer_records WHERE user_id = ?1",
        "DELETE FROM sadaqah_records WHERE user_id = ?1",
        "DELETE FROM app_settings WHERE user_id = ?1",
        "DELETE FROM sessions WHERE user_id = ?1",
        "DELETE FROM saved_queries WHERE user_id = ?1",
        "DELETE FROM recovery_codes WHERE user_id = ?1",
        "DELETE FROM change_log WHERE owner_id = ?1",
        "DELETE FROM jobs WHERE user_id = ?1",
    ] {
        tx.execute(sql, params![id]).await?;
    }
    tx.execute(
        "UPDATE users SET username = ?1, password_hash = ?2, active = 0, role = 'member', totp_secret = NULL, totp_enabled = 0,
                last_login_at = NULL, updated_at = ?3, row_version = row_version + 1 WHERE id = ?4",
        params![anon_name, dead_hash, now, id],
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn role_counts(conn: &Connection) -> ServiceResult<Vec<(Role, u32)>> {
    let mut out = Vec::new();
    for role in Role::ALL {
        let n = database::scalar_i64(conn, "SELECT COUNT(*) FROM users WHERE role = ?1 AND active = 1", params![role.as_str()]).await?;
        out.push((role, n as u32));
    }
    Ok(out)
}
