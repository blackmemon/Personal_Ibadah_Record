//! Background jobs and scheduled housekeeping. Used by the `worker` binary and, when enabled, by the
//! gateway's embedded worker. Status is honest: a job that took too long says `timed_out`.

use auth::Actor;
use chrono::Duration;
use serde::{Deserialize, Serialize};
use shared::ids::JobId;
use shared::jobs::{JobAccepted, JobStatus, JobView};
use shared::query::QueryRequest;
use shared::time::to_rfc3339;

use crate::core::{App, ServiceError, ServiceResult};
use crate::repositories::{idempotency, jobs as repo};
use crate::services::{account, backup};
use crate::{exports, outbox};

/// A job that runs longer than this is marked `timed_out`.
pub const JOB_TIMEOUT_MINUTES: i64 = 10;

#[derive(Serialize, Deserialize)]
struct ExportParams {
    module: String,
    request: QueryRequest,
}

pub async fn enqueue_export(app: &App, actor: &Actor, module: &str, req: &QueryRequest) -> ServiceResult<JobAccepted> {
    let id = format!("job-{}", auth::new_session_token());
    let params =
        serde_json::to_string(&ExportParams { module: module.to_string(), request: req.clone() }).map_err(|e| ServiceError::Internal(e.to_string()))?;
    let conn = app.db.conn().await?;
    repo::insert(&conn, &id, actor.user_id.0, "export", &params, &app.clock.now_text()).await?;
    Ok(JobAccepted { status_url: format!("/api/v1/jobs/{id}"), job_id: JobId(id) })
}

pub async fn get(app: &App, actor: &Actor, id: &str) -> ServiceResult<JobView> {
    let conn = app.db.conn().await?;
    repo::find_view(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
}

/// `(file name, text)` of a finished export.
pub async fn result(app: &App, actor: &Actor, id: &str) -> ServiceResult<(String, String)> {
    let conn = app.db.conn().await?;
    repo::result(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
}

pub async fn cancel(app: &App, actor: &Actor, id: &str) -> ServiceResult<JobView> {
    let conn = app.db.conn().await?;
    if !repo::cancel(&conn, actor.user_id.0, id, &app.clock.now_text()).await? {
        // only queued jobs can be cancelled
        let view = repo::find_view(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)?;
        if view.status != JobStatus::Cancelled {
            return Err(ServiceError::conflict("Only a waiting job can be cancelled."));
        }
    }
    repo::find_view(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
}

/// Run one queued job. Returns false when the queue is empty.
pub async fn run_next(app: &App) -> ServiceResult<bool> {
    let conn = app.db.conn().await?;
    let Some(job) = repo::claim_next(&conn, &app.clock.now_text()).await? else {
        return Ok(false);
    };
    let outcome = async {
        match job.kind.as_str() {
            "export" => {
                let p: ExportParams = serde_json::from_str(&job.params_json).map_err(|e| ServiceError::Internal(e.to_string()))?;
                let actor = account::actor_for_user(app, job.user_id, &job.id).await?;
                exports::build(app, &actor, &p.module, &p.request).await
            }
            other => Err(ServiceError::Internal(format!("unknown job kind {other}"))),
        }
    }
    .await;
    let now = app.clock.now_text();
    match outcome {
        Ok((name, text)) => repo::finish(&conn, &job.id, JobStatus::Succeeded, &now, Some(&name), Some(&text), None).await?,
        Err(e) => {
            tracing::error!("job {} failed: {e}", job.id);
            let message = match &e {
                ServiceError::Forbidden => "You no longer have permission for this export.".to_string(),
                ServiceError::Validation(v) => v.first().map(|f| f.message.clone()).unwrap_or_default(),
                _ => "The export failed. Try again later.".to_string(),
            };
            repo::finish(&conn, &job.id, JobStatus::Failed, &now, None, None, Some(&message)).await?
        }
    }
    Ok(true)
}

/// Run queued jobs until the queue is empty (bounded per call).
pub async fn run_pending(app: &App) -> ServiceResult<usize> {
    let mut n = 0;
    while n < 50 && run_next(app).await? {
        n += 1;
    }
    Ok(n)
}

/// Scheduled housekeeping: time out stuck jobs, daily backup, purge dead sessions and old keys,
/// process the outbox. Safe to call as often as you like.
pub async fn tick(app: &App) -> ServiceResult<()> {
    let conn = app.db.conn().await?;
    let now = app.clock.now();
    repo::time_out_stale(&conn, &to_rfc3339(now - Duration::minutes(JOB_TIMEOUT_MINUTES)), &to_rfc3339(now)).await?;
    auth::sessions::purge_dead(&conn, &to_rfc3339(now)).await?;
    idempotency::purge_before(&conn, &to_rfc3339(now - Duration::hours(24))).await?;
    match backup::auto_backup_if_due(app).await {
        Ok(Some(info)) => tracing::info!("automatic backup {}", info.name),
        Ok(None) => {}
        Err(e) => tracing::error!("automatic backup failed: {e}"),
    }
    outbox::process_pending(app, 500).await?;
    Ok(())
}
