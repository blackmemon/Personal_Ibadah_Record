//! Data exports. Prayers and sadaqah use the strict re-importable CSV format; every other module
//! uses the query engine's own CSV export. Large exports become background jobs (202 + job resource).

use auth::Actor;
use shared::jobs::JobAccepted;
use shared::modules::users::perm;
use shared::query::{PageRequest, QueryRequest, SortKey};

use crate::audit;
use crate::core::{App, ServiceError, ServiceResult};
use crate::domain::csvio;
use crate::modules::{PRAYERS, SADAQAH};
use crate::services::metrics::{row_to_prayer, row_to_sadaqah};

/// More rows than this and the export runs as a job.
pub const INLINE_LIMIT: u64 = 2_000;

pub enum ExportOutcome {
    Ready { file_name: String, csv: String },
    Accepted(JobAccepted),
}

/// Build the file now (also used by the worker for queued exports).
pub async fn build(app: &App, actor: &Actor, module: &str, req: &QueryRequest) -> ServiceResult<(String, String)> {
    let def = app.engine.registry().get(module)?;
    crate::services::require(actor, def.read_permission)?;
    if def.export_permission.is_none_or(|p| !actor.can(p)) {
        return Err(ServiceError::Forbidden);
    }
    let conn = app.db.conn().await?;
    let (name, csv, rows) = match module {
        PRAYERS => {
            let cols = ["date", "fajr", "dhuhr", "asr", "maghrib", "isha", "notes"].map(String::from).to_vec();
            let sort = vec![SortKey { field: "date".into(), descending: false }];
            let rows = app.engine.fetch_all(&conn, actor, PRAYERS, req.filter.as_ref(), Some(cols), sort).await?;
            let records: Vec<_> = rows.iter().filter_map(row_to_prayer).collect();
            ("prayer-records.csv".to_string(), csvio::export_prayers(&records), records.len())
        }
        SADAQAH => {
            let cols = ["month", "salary", "sadaqah_rate", "planned_sadaqah", "payment_date", "notes"].map(String::from).to_vec();
            let sort = vec![SortKey { field: "month".into(), descending: false }];
            let rows = app.engine.fetch_all(&conn, actor, SADAQAH, req.filter.as_ref(), Some(cols), sort).await?;
            let mut records: Vec<_> = rows.iter().filter_map(row_to_sadaqah).collect();
            // the notes column is part of the file format
            for (r, row) in records.iter_mut().zip(&rows) {
                r.notes = row.get("notes").and_then(|v| v.as_str()).map(String::from);
            }
            ("sadaqah-records.csv".to_string(), csvio::export_sadaqah(&records), records.len())
        }
        other => {
            let file = app.engine.export_csv(&conn, actor, other, req).await?;
            (file.file_name, file.csv, file.rows)
        }
    };
    audit::log(app, Some(actor), "export", "ok", None, &format!("{module}: {rows} rows")).await;
    Ok((name, csv))
}

pub async fn request(app: &App, actor: &Actor, module: &str, req: &QueryRequest) -> ServiceResult<ExportOutcome> {
    let def = app.engine.registry().get(module)?;
    if def.export_permission.is_none_or(|p| !actor.can(p)) {
        return Err(ServiceError::Forbidden);
    }
    let probe =
        QueryRequest { page: PageRequest::Offset { page: 1, size: 1 }, search: None, filter: req.filter.clone(), sort: vec![], columns: None, totals: false };
    let total = crate::services::query::execute(app, actor, module, &probe).await?.total.unwrap_or(0);
    if total > INLINE_LIMIT {
        let accepted = crate::jobs::enqueue_export(app, actor, module, req).await?;
        return Ok(ExportOutcome::Accepted(accepted));
    }
    let (file_name, csv) = build(app, actor, module, req).await?;
    Ok(ExportOutcome::Ready { file_name, csv })
}

pub fn can_export_any(actor: &Actor) -> bool {
    actor.can(perm::DATA_IO)
}

/// Spreadsheet formula protection for single cells (shared with reports).
pub fn escape_cell(text: &str) -> String {
    query_engine::exports::escape_cell(text)
}
