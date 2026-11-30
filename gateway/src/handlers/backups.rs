use backend::services::backup;
use hyper::StatusCode;
use shared::modules::users::Confirm;

use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::HResult;

pub async fn list(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&backup::admin_list(&ctx.app, ctx.actor()?).await?))
}

pub async fn create(ctx: Ctx) -> HResult {
    Ok(Resp::json(StatusCode::CREATED, &backup::admin_create(&ctx.app, ctx.actor()?).await?))
}

pub async fn download(ctx: Ctx) -> HResult {
    let path = backup::admin_path(&ctx.app, ctx.actor()?, ctx.param("name")?).await?;
    let bytes = tokio::fs::read(&path).await.map_err(|e| backend::ServiceError::Internal(e.to_string()))?;
    let name = ctx.param("name")?.to_string();
    Ok(Resp::bytes(StatusCode::OK, "application/octet-stream", bytes.into()).with("content-disposition", &format!("attachment; filename=\"{name}\"")))
}

pub async fn restore(ctx: Ctx) -> HResult {
    let c: Confirm = ctx.json()?;
    let safety = backup::admin_restore(&ctx.app, ctx.actor()?, ctx.param("name")?, c.confirm).await?;
    Ok(Resp::ok(&safety))
}
