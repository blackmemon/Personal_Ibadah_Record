use backend::services::users;
use shared::modules::settings::SecurityInfo;
use shared::modules::users::{Confirm, NewUser, UserPatch};

use super::{created, with_etag};
use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::HResult;

pub async fn create(ctx: Ctx) -> HResult {
    let req: NewUser = ctx.json()?;
    let u = users::create(&ctx.app, ctx.actor()?, req).await?;
    Ok(created(&u, &format!("/api/v1/users/{}", u.id), u.row_version))
}

pub async fn get(ctx: Ctx) -> HResult {
    let u = users::get(&ctx.app, ctx.actor()?, ctx.id("id")?).await?;
    Ok(with_etag(&u, u.row_version))
}

pub async fn patch(ctx: Ctx) -> HResult {
    let patch: UserPatch = ctx.json()?;
    let u = users::patch(&ctx.app, ctx.actor()?, ctx.id("id")?, ctx.if_match(), patch).await?;
    Ok(with_etag(&u, u.row_version))
}

pub async fn erase(ctx: Ctx) -> HResult {
    let c: Confirm = ctx.json()?;
    users::erase(&ctx.app, ctx.actor()?, ctx.id("id")?, c.confirm).await?;
    Ok(Resp::no_content())
}

pub async fn roles(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&users::roles(&ctx.app, ctx.actor()?).await?))
}

/// Read-only: the 24-hour limit and the keep-forever rule are fixed and cannot be edited.
pub async fn security(ctx: Ctx) -> HResult {
    let s = &ctx.app.settings;
    Ok(Resp::ok(&SecurityInfo {
        idle_timeout_secs: s.idle_timeout_secs,
        session_hard_limit_secs: s.session_max_secs,
        max_login_failures: s.max_login_failures,
        lockout_secs: s.lockout_secs,
        data_retention: "Records are kept until the person deletes them.".to_string(),
    }))
}
