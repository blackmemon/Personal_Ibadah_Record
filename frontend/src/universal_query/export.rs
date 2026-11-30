//! Export of the current query: CSV always. Large exports become background jobs (202) that are polled.

use shared::jobs::{JobAccepted, JobStatus, JobView};
use shared::query::QueryRequest;

use crate::services::api::{file_name, Api, ApiResult, Failure, Opts};
use crate::services::browser;

#[derive(Debug, Clone)]
pub enum Outcome {
    Downloaded(String),
    /// A job was queued; the file is downloaded when it finishes.
    Queued(JobAccepted),
}

/// Ask for the export. A 200 is downloaded at once; a 202 returns the job.
pub async fn request(api: Api, module: &'static str, req: QueryRequest) -> ApiResult<Outcome> {
    let raw = api.post_raw(&format!("/exports/{module}"), &req, Opts::default()).await?;
    if raw.status == 202 {
        let accepted: JobAccepted = serde_json::from_slice(&raw.bytes).map_err(|_| Failure {
            status: 0,
            code: "unreadable".into(),
            message: "The server sent an answer the app could not read.".into(),
            errors: vec![],
            current_version: None,
        })?;
        return Ok(Outcome::Queued(accepted));
    }
    let name = file_name(&raw, &format!("{module}.csv"));
    browser::download(&name, "text/csv", &raw.bytes).map_err(|m| Failure {
        status: 0,
        code: "download".into(),
        message: m,
        errors: vec![],
        current_version: None,
    })?;
    Ok(Outcome::Downloaded(name))
}

/// Poll a job with backoff until it is final, then download its file.
pub async fn finish_job(api: Api, job: JobAccepted) -> ApiResult<String> {
    let mut wait = 500u32;
    for _ in 0..40 {
        let view: JobView = api.get(&job.status_url.replacen("/api/v1", "", 1)).await?;
        match view.status {
            JobStatus::Succeeded => {
                let url = view.result_url.unwrap_or_default().replacen("/api/v1", "", 1);
                let raw = api.get_raw(&url).await?;
                let name = file_name(&raw, "export.csv");
                browser::download(&name, "text/csv", &raw.bytes).map_err(|m| Failure {
                    status: 0,
                    code: "download".into(),
                    message: m,
                    errors: vec![],
                    current_version: None,
                })?;
                return Ok(name);
            }
            s if s.is_final() => {
                return Err(Failure {
                    status: 0,
                    code: "job".into(),
                    message: view.error.unwrap_or_else(|| "The export did not finish.".to_string()),
                    errors: vec![],
                    current_version: None,
                });
            }
            _ => {
                browser::sleep(wait).await;
                wait = (wait * 2).min(4_000);
            }
        }
    }
    Err(Failure { status: 0, code: "job".into(), message: "The export is taking long. Check again later.".into(), errors: vec![], current_version: None })
}
