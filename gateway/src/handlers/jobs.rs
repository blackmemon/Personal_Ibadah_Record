use backend::jobs;

use super::csv_download;
use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::HResult;

pub async fn get(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&jobs::get(&ctx.app, ctx.actor()?, ctx.param("id")?).await?))
}

pub async fn result(ctx: Ctx) -> HResult {
    let (name, text) = jobs::result(&ctx.app, ctx.actor()?, ctx.param("id")?).await?;
    Ok(csv_download(&name, text))
}

pub async fn cancel(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&jobs::cancel(&ctx.app, ctx.actor()?, ctx.param("id")?).await?))
}
