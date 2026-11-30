use hyper::StatusCode;

use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::HResult;

pub async fn live(_ctx: Ctx) -> HResult {
    Ok(Resp::text(StatusCode::OK, "application/json", r#"{"status":"live"}"#.to_string()))
}

/// Ready only when the database answers.
pub async fn ready(ctx: Ctx) -> HResult {
    if ctx.app.ping().await {
        Ok(Resp::text(StatusCode::OK, "application/json", r#"{"status":"ready"}"#.to_string()))
    } else {
        Ok(Resp::text(StatusCode::SERVICE_UNAVAILABLE, "application/json", r#"{"status":"not_ready"}"#.to_string()))
    }
}
