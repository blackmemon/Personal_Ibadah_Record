use backend::exports::{self, ExportOutcome};
use backend::reports;
use backend::services::imports::{self, Kind};
use hyper::StatusCode;
use shared::modules::imports::ImportMode;
use shared::query::QueryRequest;

use super::csv_download;
use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::{Fail, HResult};

fn kind(ctx: &Ctx) -> Result<Kind, Fail> {
    Kind::parse(ctx.param("module")?).ok_or(Fail::Service(backend::ServiceError::NotFound))
}

pub async fn template(ctx: Ctx) -> HResult {
    let k = kind(&ctx)?;
    let name = format!("{}-template.csv", k.name());
    Ok(csv_download(&name, imports::template(&k)))
}

/// `POST /imports/{module}?mode=insert|replace&dry_run=true`
pub async fn import(ctx: Ctx) -> HResult {
    let k = kind(&ctx)?;
    let mode = match ctx.query("mode") {
        None => ImportMode::Insert,
        Some(m) => ImportMode::parse(m).ok_or_else(|| Fail::BadRequest("mode must be insert or replace.".into()))?,
    };
    let data = ctx.csv_body()?;
    let actor = ctx.actor()?;
    if ctx.query("dry_run") == Some("true") {
        return Ok(Resp::ok(&imports::preview(&ctx.app, actor, &k, mode, data).await?));
    }
    Ok(Resp::ok(&imports::commit(&ctx.app, actor, &k, mode, data).await?))
}

/// `POST /exports/{module}`: 200 with the file, or 202 with a job for large exports.
pub async fn export(ctx: Ctx) -> HResult {
    let req: QueryRequest = ctx.json_or_default()?;
    match exports::request(&ctx.app, ctx.actor()?, ctx.param("module")?, &req).await? {
        ExportOutcome::Ready { file_name, csv } => Ok(csv_download(&file_name, csv)),
        ExportOutcome::Accepted(a) => Ok(Resp::json(StatusCode::ACCEPTED, &a).with("location", &a.status_url)),
    }
}

pub async fn summary(ctx: Ctx) -> HResult {
    Ok(csv_download("summary.csv", reports::summary_csv(&ctx.app, ctx.actor()?).await?))
}
