use auth::{csrf_cookie, new_csrf_token, sessions};
use backend::services::account;
use hyper::StatusCode;
use shared::auth::{CsrfToken, LoginOutcome, LoginRequest, MfaVerify, SetupRequest};

use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::HResult;

pub async fn csrf(ctx: Ctx) -> HResult {
    let token = new_csrf_token();
    let needs_setup = account::needs_setup(&ctx.app).await?;
    Ok(Resp::ok(&CsrfToken { csrf_token: token.clone(), needs_setup }).with("set-cookie", &csrf_cookie(&token, ctx.app.settings.secure_cookies)))
}

pub async fn setup(ctx: Ctx) -> HResult {
    let req: SetupRequest = ctx.json()?;
    let started = account::setup(&ctx.app, req, ctx.ip.as_deref()).await?;
    let cookie = sessions::cookie(&ctx.app.settings, &started.token);
    Ok(Resp::json(StatusCode::CREATED, &LoginOutcome::Done { session: started.info }).with("set-cookie", &cookie))
}

pub async fn login(ctx: Ctx) -> HResult {
    let req: LoginRequest = ctx.json()?;
    let (outcome, started) = account::login(&ctx.app, req, ctx.ip.as_deref(), ctx.old_token.as_deref()).await?;
    Ok(Resp::ok(&outcome).with("set-cookie", &sessions::cookie(&ctx.app.settings, &started.token)))
}

pub async fn mfa_verify(ctx: Ctx) -> HResult {
    let req: MfaVerify = ctx.json()?;
    let info = account::mfa_verify(&ctx.app, ctx.session()?, req, ctx.ip.as_deref()).await?;
    Ok(Resp::ok(&info))
}

pub async fn logout(ctx: Ctx) -> HResult {
    let session = ctx.session()?;
    if session.mfa_pending {
        account::abandon(&ctx.app, session).await?;
    } else {
        account::logout(&ctx.app, ctx.actor()?).await?;
    }
    Ok(Resp::no_content().with("set-cookie", &sessions::clear_cookie(&ctx.app.settings)))
}

pub async fn session(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&account::session_info(&ctx.app, ctx.session()?)))
}
