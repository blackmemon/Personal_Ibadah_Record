use backend::services::records;
use shared::modules::prayers::PrayerInput;
use shared::modules::sadaqah::SadaqahInput;
use shared::modules::settings::Settings;

use super::{created, with_etag};
use crate::ctx::Ctx;
use crate::http::Resp;
use crate::router::HResult;

pub async fn prayer_create(ctx: Ctx) -> HResult {
    let input: PrayerInput = ctx.json()?;
    let r = records::create_prayer(&ctx.app, ctx.actor()?, input, ctx.idempotency_key()).await?;
    Ok(created(&r, &format!("/api/v1/prayer-records/{}", r.id), r.row_version))
}

pub async fn prayer_get(ctx: Ctx) -> HResult {
    let r = records::get_prayer(&ctx.app, ctx.actor()?, ctx.id("id")?).await?;
    Ok(with_etag(&r, r.row_version))
}

pub async fn prayer_patch(ctx: Ctx) -> HResult {
    let input: PrayerInput = ctx.json()?;
    let r = records::update_prayer(&ctx.app, ctx.actor()?, ctx.id("id")?, ctx.if_match(), input).await?;
    Ok(with_etag(&r, r.row_version))
}

pub async fn prayer_delete(ctx: Ctx) -> HResult {
    records::delete_prayer(&ctx.app, ctx.actor()?, ctx.id("id")?, ctx.if_match()).await?;
    Ok(Resp::no_content())
}

pub async fn sadaqah_create(ctx: Ctx) -> HResult {
    let input: SadaqahInput = ctx.json()?;
    let r = records::create_sadaqah(&ctx.app, ctx.actor()?, input, ctx.idempotency_key()).await?;
    Ok(created(&r, &format!("/api/v1/sadaqah-records/{}", r.id), r.row_version))
}

pub async fn sadaqah_get(ctx: Ctx) -> HResult {
    let r = records::get_sadaqah(&ctx.app, ctx.actor()?, ctx.id("id")?).await?;
    Ok(with_etag(&r, r.row_version))
}

pub async fn sadaqah_patch(ctx: Ctx) -> HResult {
    let input: SadaqahInput = ctx.json()?;
    let r = records::update_sadaqah(&ctx.app, ctx.actor()?, ctx.id("id")?, ctx.if_match(), input).await?;
    Ok(with_etag(&r, r.row_version))
}

pub async fn sadaqah_delete(ctx: Ctx) -> HResult {
    records::delete_sadaqah(&ctx.app, ctx.actor()?, ctx.id("id")?, ctx.if_match()).await?;
    Ok(Resp::no_content())
}

pub async fn settings_get(ctx: Ctx) -> HResult {
    Ok(Resp::ok(&records::get_settings(&ctx.app, ctx.actor()?).await?))
}

pub async fn settings_patch(ctx: Ctx) -> HResult {
    let s: Settings = ctx.json()?;
    Ok(Resp::ok(&records::put_settings(&ctx.app, ctx.actor()?, s).await?))
}
