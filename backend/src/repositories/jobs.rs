use database::{params, Connection};
use shared::ids::JobId;
use shared::jobs::{JobStatus, JobView};

use crate::core::ServiceResult;

pub struct JobRow {
    pub id: String,
    pub user_id: i64,
    pub kind: String,
    pub params_json: String,
}

pub async fn insert(conn: &Connection, id: &str, user_id: i64, kind: &str, params_json: &str, now: &str) -> ServiceResult<()> {
    conn.execute(
        "INSERT INTO jobs (id, user_id, kind, status, params_json, created_at) VALUES (?1, ?2, ?3, 'queued', ?4, ?5)",
        params![id, user_id, kind, params_json, now],
    )
    .await?;
    Ok(())
}

fn view(r: &database::Row, has_result: bool) -> ServiceResult<JobView> {
    let id: String = r.get(0)?;
    let status: String = r.get(2)?;
    Ok(JobView {
        result_url: (has_result && status == "succeeded").then(|| format!("/api/v1/jobs/{id}/result")),
        job_id: JobId(id),
        kind: r.get(1)?,
        status: JobStatus::parse(&status).unwrap_or(JobStatus::Failed),
        progress: r.get::<Option<i64>>(3)?.map(|p| p.clamp(0, 100) as u8),
        error: r.get(4)?,
        created_at: r.get(5)?,
    })
}

pub async fn find_view(conn: &Connection, user_id: i64, id: &str) -> ServiceResult<Option<JobView>> {
    let mut rows = conn
        .query("SELECT id, kind, status, progress, error, created_at, result_text IS NOT NULL FROM jobs WHERE id = ?1 AND user_id = ?2", params![id, user_id])
        .await?;
    match rows.next().await? {
        Some(r) => Ok(Some(view(&r, r.get::<i64>(6)? == 1)?)),
        None => Ok(None),
    }
}

pub async fn result(conn: &Connection, user_id: i64, id: &str) -> ServiceResult<Option<(String, String)>> {
    let mut rows =
        conn.query("SELECT result_name, result_text FROM jobs WHERE id = ?1 AND user_id = ?2 AND status = 'succeeded'", params![id, user_id]).await?;
    match rows.next().await? {
        Some(r) => Ok(Some((r.get::<Option<String>>(0)?.unwrap_or_default(), r.get::<Option<String>>(1)?.unwrap_or_default()))),
        None => Ok(None),
    }
}

/// Claim the oldest queued job (one worker wins).
pub async fn claim_next(conn: &Connection, now: &str) -> ServiceResult<Option<JobRow>> {
    let mut rows = conn.query("SELECT id, user_id, kind, params_json FROM jobs WHERE status = 'queued' ORDER BY created_at LIMIT 1", ()).await?;
    let Some(r) = rows.next().await? else { return Ok(None) };
    let job = JobRow { id: r.get(0)?, user_id: r.get(1)?, kind: r.get(2)?, params_json: r.get(3)? };
    let n = conn
        .execute(
            "UPDATE jobs SET status = 'running', started_at = ?1, attempts = attempts + 1 WHERE id = ?2 AND status = 'queued'",
            params![now, job.id.as_str()],
        )
        .await?;
    Ok((n == 1).then_some(job))
}

pub async fn finish(
    conn: &Connection,
    id: &str,
    status: JobStatus,
    now: &str,
    name: Option<&str>,
    text: Option<&str>,
    error: Option<&str>,
) -> ServiceResult<()> {
    conn.execute(
        "UPDATE jobs SET status = ?1, finished_at = ?2, progress = 100, result_name = ?3, result_text = ?4, error = ?5 WHERE id = ?6",
        params![status.as_str(), now, name, text, error, id],
    )
    .await?;
    Ok(())
}

pub async fn cancel(conn: &Connection, user_id: i64, id: &str, now: &str) -> ServiceResult<bool> {
    Ok(conn
        .execute("UPDATE jobs SET status = 'cancelled', finished_at = ?1 WHERE id = ?2 AND user_id = ?3 AND status = 'queued'", params![now, id, user_id])
        .await?
        == 1)
}

/// A job that has been running for too long is reported honestly as timed out.
pub async fn time_out_stale(conn: &Connection, before: &str, now: &str) -> ServiceResult<u64> {
    Ok(conn
        .execute(
            "UPDATE jobs SET status = 'timed_out', finished_at = ?1, error = 'The job took too long and was stopped.'
             WHERE status = 'running' AND started_at < ?2",
            params![now, before],
        )
        .await?)
}
