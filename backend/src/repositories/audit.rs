use database::{params, Connection};
use query_engine::cache::bump_version;

use crate::core::ServiceResult;

pub struct AuditLine<'a> {
    pub at: &'a str,
    pub actor_id: Option<i64>,
    pub actor_name: Option<&'a str>,
    pub role: Option<&'a str>,
    pub ip: Option<&'a str>,
    pub event: &'a str,
    pub result: &'a str,
    pub record_type: Option<&'a str>,
    pub record_id: Option<i64>,
    pub session_id: Option<i64>,
    pub detail: &'a str,
}

pub async fn append(conn: &Connection, l: &AuditLine<'_>) -> ServiceResult<()> {
    conn.execute(
        "INSERT INTO audit_log (at, actor_id, actor_name, role, ip, event, result, record_type, record_id, session_id, detail)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![l.at, l.actor_id, l.actor_name, l.role, l.ip, l.event, l.result, l.record_type, l.record_id, l.session_id, l.detail],
    )
    .await?;
    bump_version(conn, "audit_log", 0).await?;
    Ok(())
}
