use backend::services::{metrics, query};
use hyper::StatusCode;
use shared::query::{MetricsRequest, QueryRequest, SavedQueryInput};

use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::{Fail, HResult};

pub async fn schema(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&query::schema(&ctx.app, ctx.actor()?, ctx.param("module")?).await?))
}

pub async fn execute(ctx: Ctx) -> HResult {
    let req: QueryRequest = ctx.json()?;
    Ok(Resp::ok(&query::execute(&ctx.app, ctx.actor()?, ctx.param("module")?, &req).await?))
}

pub async fn metrics(ctx: Ctx) -> HResult {
    let req: MetricsRequest = ctx.json()?;
    Ok(Resp::ok(&metrics::compute(&ctx.app, ctx.actor()?, ctx.param("module")?, &req).await?))
}

pub async fn saved_list(ctx: Ctx) -> HResult {
    let module = ctx.query("module").ok_or_else(|| Fail::BadRequest("Say which module with ?module=".into()))?;
    Ok(Resp::ok(&query::list_saved(&ctx.app, ctx.actor()?, module).await?))
}

pub async fn saved_create(ctx: Ctx) -> HResult {
    let module = ctx.query("module").ok_or_else(|| Fail::BadRequest("Say which module with ?module=".into()))?.to_string();
    let input: SavedQueryInput = ctx.json()?;
    let saved = query::save(&ctx.app, ctx.actor()?, &module, input).await?;
    Ok(Resp::json(StatusCode::CREATED, &saved).with("location", &format!("/api/v1/saved-queries/{}", saved.id)))
}

pub async fn saved_delete(ctx: Ctx) -> HResult {
    query::delete_saved(&ctx.app, ctx.actor()?, ctx.id("id")?).await?;
    Ok(Resp::no_content())
}
