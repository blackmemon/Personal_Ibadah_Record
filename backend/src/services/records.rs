//! Daily prayer records, sadaqah months and personal settings: create, change, delete.
//! Every change runs in ONE transaction that also writes the change log, the data version and the outbox event.

use auth::Actor;
use database::Connection;
use query_engine::cache::bump_version;
use shared::modules::prayers::{PrayerInput, PrayerRecord};
use shared::modules::sadaqah::{SadaqahInput, SadaqahRecord};
use shared::modules::settings::Settings;
use shared::modules::users::perm;

use super::idempotency;
use super::{require, require_version};
use crate::audit;
use crate::core::{App, ServiceError, ServiceResult};
use crate::domain::validation::{validate_prayer, validate_sadaqah};
use crate::modules::{PRAYERS, SADAQAH};
use crate::repositories::change_log::{self, ChangeLine};
use crate::repositories::{outbox, prayers, sadaqah, settings as settings_repo};

type Diff = Vec<(&'static str, Option<String>, Option<String>)>;

fn yn(b: bool) -> Option<String> {
    Some(if b { "yes" } else { "no" }.to_string())
}

fn prayer_fields(r: &PrayerInput) -> Diff {
    vec![
        ("date", Some(r.date.to_string()), None),
        ("fajr", yn(r.fajr), None),
        ("dhuhr", yn(r.dhuhr), None),
        ("asr", yn(r.asr), None),
        ("maghrib", yn(r.maghrib), None),
        ("isha", yn(r.isha), None),
        ("notes", r.notes.as_ref().map(|_| "(text)".to_string()), None),
    ]
}

/// Field-by-field differences. Notes and money values are masked in the change log.
fn prayer_diff(old: &PrayerInput, new: &PrayerInput) -> Diff {
    prayer_fields(old).into_iter().zip(prayer_fields(new)).filter(|(o, n)| o.1 != n.1).map(|(o, n)| (o.0, o.1, n.1)).collect()
}

fn sadaqah_fields(r: &SadaqahInput) -> Diff {
    let mask = |present: bool| present.then(|| "(set)".to_string());
    vec![
        ("month", Some(r.month.to_string()), None),
        ("salary", mask(r.salary > 0), None),
        ("sadaqah_rate", r.sadaqah_rate.map(|v| format!("{:.2}%", v * 100.0)), None),
        ("planned_sadaqah", mask(r.planned_sadaqah > 0), None),
        ("payment_date", r.payment_date.map(|d| d.to_string()), None),
        ("notes", r.notes.as_ref().map(|_| "(text)".to_string()), None),
    ]
}

fn sadaqah_diff(old: &SadaqahInput, new: &SadaqahInput) -> Diff {
    // salary and planned amounts differ in value, not only in presence, so compare the raw numbers
    let mut out: Diff = sadaqah_fields(old).into_iter().zip(sadaqah_fields(new)).filter(|(o, n)| o.1 != n.1).map(|(o, n)| (o.0, o.1, n.1)).collect();
    if old.salary != new.salary && !out.iter().any(|d| d.0 == "salary") {
        out.push(("salary", Some("(set)".into()), Some("(changed)".into())));
    }
    if old.planned_sadaqah != new.planned_sadaqah && !out.iter().any(|d| d.0 == "planned_sadaqah") {
        out.push(("planned_sadaqah", Some("(set)".into()), Some("(changed)".into())));
    }
    out
}

#[allow(clippy::too_many_arguments)]
async fn one_change(
    conn: &Connection,
    now: &str,
    actor: &Actor,
    record_type: &str,
    record_id: i64,
    action: &str,
    field: Option<&str>,
    old: Option<&str>,
    new: Option<&str>,
) -> ServiceResult<()> {
    change_log::append(
        conn,
        &ChangeLine {
            at: now,
            actor_id: Some(actor.user_id.0),
            actor_name: Some(&actor.username),
            owner_id: Some(actor.user_id.0),
            record_type,
            record_id,
            action,
            field,
            old_value: old,
            new_value: new,
        },
    )
    .await
}

async fn log_changes(conn: &Connection, app: &App, actor: &Actor, record_type: &str, record_id: i64, action: &str, diff: Diff) -> ServiceResult<()> {
    let now = app.clock.now_text();
    if diff.is_empty() {
        one_change(conn, &now, actor, record_type, record_id, action, None, None, None).await?;
    }
    for (field, old, new) in &diff {
        one_change(conn, &now, actor, record_type, record_id, action, Some(field), old.as_deref(), new.as_deref()).await?;
    }
    Ok(())
}

async fn after_write(conn: &Connection, app: &App, actor: &Actor, module: &str, id: i64, kind: &str) -> ServiceResult<()> {
    bump_version(conn, module, actor.user_id.0).await?;
    outbox::emit(conn, &app.clock.now_text(), kind, module, Some(actor.user_id.0), &format!("{{\"id\":{id}}}")).await?;
    Ok(())
}

async fn future_planning(conn: &Connection, actor: &Actor) -> ServiceResult<bool> {
    Ok(settings_repo::get(conn, actor.user_id.0).await?.future_planning_enabled)
}

// ---------------- prayers ----------------

pub async fn get_prayer(app: &App, actor: &Actor, id: i64) -> ServiceResult<PrayerRecord> {
    require(actor, perm::RECORDS)?;
    let conn = app.db.conn().await?;
    prayers::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
}

pub async fn create_prayer(app: &App, actor: &Actor, input: PrayerInput, idempotency_key: Option<&str>) -> ServiceResult<PrayerRecord> {
    require(actor, perm::RECORDS)?;
    let hash = idempotency::hash_of(&input);
    idempotency::run(app, actor, "create_prayer", idempotency_key, hash, || async {
        let conn = app.db.conn().await?;
        let mut input = input;
        validate_prayer(&mut input, app.clock.latest_possible_today(), future_planning(&conn, actor).await?)?;
        let tx = conn.transaction().await?;
        let id = prayers::insert(&tx, actor.user_id.0, &input, &app.clock.now_text()).await?;
        let fields: Diff = prayer_fields(&input).into_iter().map(|(f, v, _)| (f, None, v)).collect();
        log_changes(&tx, app, actor, "prayer_record", id, "create", fields).await?;
        after_write(&tx, app, actor, PRAYERS, id, "record.created").await?;
        tx.commit().await?;
        prayers::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
    })
    .await
}

pub async fn update_prayer(app: &App, actor: &Actor, id: i64, if_match: Option<i64>, input: PrayerInput) -> ServiceResult<PrayerRecord> {
    require(actor, perm::RECORDS)?;
    let expected = require_version(if_match)?;
    let conn = app.db.conn().await?;
    let mut input = input;
    validate_prayer(&mut input, app.clock.latest_possible_today(), future_planning(&conn, actor).await?)?;
    let current = prayers::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)?;
    if current.row_version != expected {
        return Err(ServiceError::StaleVersion { current: current.row_version });
    }
    let tx = conn.transaction().await?;
    if !prayers::update(&tx, actor.user_id.0, id, expected, &input, &app.clock.now_text()).await? {
        let now_version = prayers::find(&conn, actor.user_id.0, id).await?.map(|r| r.row_version).unwrap_or(0);
        return Err(ServiceError::StaleVersion { current: now_version });
    }
    log_changes(&tx, app, actor, "prayer_record", id, "update", prayer_diff(&PrayerInput::from(&current), &input)).await?;
    after_write(&tx, app, actor, PRAYERS, id, "record.updated").await?;
    tx.commit().await?;
    prayers::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
}

pub async fn delete_prayer(app: &App, actor: &Actor, id: i64, if_match: Option<i64>) -> ServiceResult<()> {
    require(actor, perm::RECORDS)?;
    let expected = require_version(if_match)?;
    let conn = app.db.conn().await?;
    let current = prayers::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)?;
    if current.row_version != expected {
        return Err(ServiceError::StaleVersion { current: current.row_version });
    }
    let tx = conn.transaction().await?;
    if !prayers::delete(&tx, actor.user_id.0, id, expected).await? {
        return Err(ServiceError::StaleVersion { current: 0 });
    }
    log_changes(&tx, app, actor, "prayer_record", id, "delete", vec![("date", Some(current.date.to_string()), None)]).await?;
    after_write(&tx, app, actor, PRAYERS, id, "record.deleted").await?;
    tx.commit().await?;
    audit::log(app, Some(actor), "prayer_deleted", "ok", Some(("prayer_record", id)), "").await;
    Ok(())
}

// ---------------- sadaqah ----------------

pub async fn get_sadaqah(app: &App, actor: &Actor, id: i64) -> ServiceResult<SadaqahRecord> {
    require(actor, perm::RECORDS)?;
    let conn = app.db.conn().await?;
    sadaqah::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
}

pub async fn create_sadaqah(app: &App, actor: &Actor, input: SadaqahInput, idempotency_key: Option<&str>) -> ServiceResult<SadaqahRecord> {
    require(actor, perm::RECORDS)?;
    let hash = idempotency::hash_of(&input);
    idempotency::run(app, actor, "create_sadaqah", idempotency_key, hash, || async {
        let conn = app.db.conn().await?;
        let mut input = input;
        validate_sadaqah(&mut input)?;
        let tx = conn.transaction().await?;
        let id = sadaqah::insert(&tx, actor.user_id.0, &input, &app.clock.now_text()).await?;
        let fields: Diff = sadaqah_fields(&input).into_iter().map(|(f, v, _)| (f, None, v)).collect();
        log_changes(&tx, app, actor, "sadaqah_record", id, "create", fields).await?;
        after_write(&tx, app, actor, SADAQAH, id, "record.created").await?;
        tx.commit().await?;
        sadaqah::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
    })
    .await
}

pub async fn update_sadaqah(app: &App, actor: &Actor, id: i64, if_match: Option<i64>, input: SadaqahInput) -> ServiceResult<SadaqahRecord> {
    require(actor, perm::RECORDS)?;
    let expected = require_version(if_match)?;
    let conn = app.db.conn().await?;
    let mut input = input;
    validate_sadaqah(&mut input)?;
    let current = sadaqah::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)?;
    if current.row_version != expected {
        return Err(ServiceError::StaleVersion { current: current.row_version });
    }
    let tx = conn.transaction().await?;
    if !sadaqah::update(&tx, actor.user_id.0, id, expected, &input, &app.clock.now_text()).await? {
        return Err(ServiceError::StaleVersion { current: 0 });
    }
    log_changes(&tx, app, actor, "sadaqah_record", id, "update", sadaqah_diff(&SadaqahInput::from(&current), &input)).await?;
    after_write(&tx, app, actor, SADAQAH, id, "record.updated").await?;
    tx.commit().await?;
    sadaqah::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)
}

pub async fn delete_sadaqah(app: &App, actor: &Actor, id: i64, if_match: Option<i64>) -> ServiceResult<()> {
    require(actor, perm::RECORDS)?;
    let expected = require_version(if_match)?;
    let conn = app.db.conn().await?;
    let current = sadaqah::find(&conn, actor.user_id.0, id).await?.ok_or(ServiceError::NotFound)?;
    if current.row_version != expected {
        return Err(ServiceError::StaleVersion { current: current.row_version });
    }
    let tx = conn.transaction().await?;
    if !sadaqah::delete(&tx, actor.user_id.0, id, expected).await? {
        return Err(ServiceError::StaleVersion { current: 0 });
    }
    log_changes(&tx, app, actor, "sadaqah_record", id, "delete", vec![("month", Some(current.month.to_string()), None)]).await?;
    after_write(&tx, app, actor, SADAQAH, id, "record.deleted").await?;
    tx.commit().await?;
    audit::log(app, Some(actor), "sadaqah_deleted", "ok", Some(("sadaqah_record", id)), "").await;
    Ok(())
}

/// Delete all of the signed-in person's own records (never anyone else's).
pub async fn clear_own_data(app: &App, actor: &Actor) -> ServiceResult<()> {
    require(actor, perm::RECORDS)?;
    let conn = app.db.conn().await?;
    let tx = conn.transaction().await?;
    let p = prayers::delete_all(&tx, actor.user_id.0).await?;
    let s = sadaqah::delete_all(&tx, actor.user_id.0).await?;
    bump_version(&tx, PRAYERS, actor.user_id.0).await?;
    bump_version(&tx, SADAQAH, actor.user_id.0).await?;
    outbox::emit(&tx, &app.clock.now_text(), "data.cleared", "records", Some(actor.user_id.0), "{}").await?;
    tx.commit().await?;
    audit::log(app, Some(actor), "data_cleared", "ok", None, &format!("{p} prayer and {s} sadaqah records")).await;
    Ok(())
}

// ---------------- settings ----------------

pub async fn get_settings(app: &App, actor: &Actor) -> ServiceResult<Settings> {
    require(actor, perm::SETTINGS)?;
    let conn = app.db.conn().await?;
    settings_repo::get(&conn, actor.user_id.0).await
}

pub async fn put_settings(app: &App, actor: &Actor, new: Settings) -> ServiceResult<Settings> {
    require(actor, perm::SETTINGS)?;
    crate::settings::validate(&new)?;
    let conn = app.db.conn().await?;
    let old = settings_repo::get(&conn, actor.user_id.0).await?;
    let tx = conn.transaction().await?;
    settings_repo::put(&tx, actor.user_id.0, &new).await?;
    let pairs: Diff = vec![
        ("default_view_year", old.default_view_year.map(|y| y.to_string()), new.default_view_year.map(|y| y.to_string())),
        ("week_starts_on", Some(old.week_starts_on.as_str().into()), Some(new.week_starts_on.as_str().into())),
        ("future_planning_enabled", Some(old.future_planning_enabled.to_string()), Some(new.future_planning_enabled.to_string())),
        ("currency_symbol", Some(old.currency_symbol.clone()), Some(new.currency_symbol.trim().to_string())),
    ];
    let changed: Diff = pairs.into_iter().filter(|(_, o, n)| o != n).collect();
    if !changed.is_empty() {
        log_changes(&tx, app, actor, "settings", actor.user_id.0, "update", changed).await?;
    }
    tx.commit().await?;
    settings_repo::get(&conn, actor.user_id.0).await
}
