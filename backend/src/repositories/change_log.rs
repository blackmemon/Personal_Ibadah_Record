use database::{params, Connection};
use query_engine::cache::bump_version;

use crate::core::ServiceResult;

pub struct ChangeLine<'a> {
    pub at: &'a str,
    pub actor_id: Option<i64>,
    pub actor_name: Option<&'a str>,
    /// The person whose data changed, or `None` for system records (people, roles).
    pub owner_id: Option<i64>,
    pub record_type: &'a str,
    pub record_id: i64,
    pub action: &'a str,
    pub field: Option<&'a str>,
    pub old_value: Option<&'a str>,
    pub new_value: Option<&'a str>,
}

pub async fn append(conn: &Connection, l: &ChangeLine<'_>) -> ServiceResult<()> {
    conn.execute(
        "INSERT INTO change_log (at, actor_id, actor_name, owner_id, record_type, record_id, action, field, old_value, new_value)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![l.at, l.actor_id, l.actor_name, l.owner_id, l.record_type, l.record_id, l.action, l.field, l.old_value, l.new_value],
    )
    .await?;
    bump_version(conn, "change_log", 0).await?;
    if let Some(o) = l.owner_id {
        bump_version(conn, "change_log", o).await?;
    }
    Ok(())
}
