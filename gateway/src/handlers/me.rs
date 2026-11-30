use backend::services::{account, records};
use hyper::StatusCode;
use shared::auth::{PasswordChange, TotpConfirm, TotpDisable};
use shared::modules::users::Confirm;

use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::{Fail, HResult};

pub async fn get(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&account::me(&ctx.app, ctx.actor()?).await?))
}

pub async fn password(ctx: Ctx) -> HResult {
    let req: PasswordChange = ctx.json()?;
    account::change_password(&ctx.app, ctx.actor()?, req).await?;
    Ok(Resp::no_content())
}

pub async fn totp_start(ctx: Ctx) -> HResult {
    Ok(Resp::json(StatusCode::CREATED, &account::totp_start(&ctx.app, ctx.actor()?).await?))
}

pub async fn totp_confirm(ctx: Ctx) -> HResult {
    let req: TotpConfirm = ctx.json()?;
    Ok(Resp::ok(&account::totp_confirm(&ctx.app, ctx.actor()?, req).await?))
}

pub async fn totp_disable(ctx: Ctx) -> HResult {
    let req: TotpDisable = ctx.json()?;
    account::totp_disable(&ctx.app, ctx.actor()?, req).await?;
    Ok(Resp::no_content())
}

pub async fn recovery_codes(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&account::recovery_codes_regenerate(&ctx.app, ctx.actor()?).await?))
}

/// Delete all of the signed-in person's own records.
pub async fn clear_data(ctx: Ctx) -> HResult {
    let c: Confirm = ctx.json()?;
    if !c.confirm {
        return Err(Fail::Service(backend::ServiceError::validation("confirm", "This action must be confirmed.")));
    }
    records::clear_own_data(&ctx.app, ctx.actor()?).await?;
    Ok(Resp::no_content())
}
