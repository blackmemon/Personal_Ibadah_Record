//! Dashboard metrics, requested by metric id. Rows come from the query engine (same permissions and
//! filters as the grids); the numbers are computed here, never in the browser.

use auth::Actor;
use query_engine::analytics::{Agg, GroupBy, Measure};
use serde_json::{json, Map, Value as Json};
use shared::modules::dashboard::metric;
use shared::modules::prayers::PrayerRecord;
use shared::modules::sadaqah::SadaqahRecord;
use shared::query::{MetricsRequest, MetricsResponse, SortKey};

use crate::core::{App, ServiceError, ServiceResult};
use crate::modules::{PRAYERS, SADAQAH, USERS};
use crate::repositories::settings as settings_repo;

fn text(row: &Map<String, Json>, key: &str) -> Option<String> {
    row.get(key).and_then(Json::as_str).map(String::from)
}

fn flag(row: &Map<String, Json>, key: &str) -> bool {
    row.get(key).and_then(Json::as_bool).unwrap_or(false)
}

pub fn row_to_prayer(row: &Map<String, Json>) -> Option<PrayerRecord> {
    Some(PrayerRecord {
        id: row.get("id")?.as_i64()?,
        date: text(row, "date")?.parse().ok()?,
        fajr: flag(row, "fajr"),
        dhuhr: flag(row, "dhuhr"),
        asr: flag(row, "asr"),
        maghrib: flag(row, "maghrib"),
        isha: flag(row, "isha"),
        notes: text(row, "notes"),
        row_version: row.get("row_version").and_then(Json::as_i64).unwrap_or(0),
    })
}

pub fn row_to_sadaqah(row: &Map<String, Json>) -> Option<SadaqahRecord> {
    Some(SadaqahRecord {
        id: row.get("id")?.as_i64()?,
        month: text(row, "month")?.parse().ok()?,
        salary: row.get("salary")?.as_i64()?,
        sadaqah_rate: row.get("sadaqah_rate").and_then(Json::as_f64),
        planned_sadaqah: row.get("planned_sadaqah")?.as_i64()?,
        payment_date: text(row, "payment_date").and_then(|t| t.parse().ok()),
        notes: None,
        row_version: row.get("row_version").and_then(Json::as_i64).unwrap_or(0),
    })
}

fn ascending(field: &str) -> Vec<SortKey> {
    vec![SortKey { field: field.to_string(), descending: false }]
}

pub async fn compute(app: &App, actor: &Actor, module: &str, req: &MetricsRequest) -> ServiceResult<MetricsResponse> {
    let def = app.engine.registry().get(module)?;
    crate::services::require(actor, def.read_permission)?;
    if req.metrics.is_empty() || req.metrics.len() > 10 {
        return Err(ServiceError::validation("metrics", "Ask for 1 to 10 metrics."));
    }
    for id in &req.metrics {
        if !def.metrics.iter().any(|m| m.id == id && actor.can(m.permission)) {
            return Err(ServiceError::validation("metrics", format!("Unknown metric: {id}")));
        }
    }
    let conn = app.db.conn().await?;
    let today = app.clock.latest_possible_today();
    let mut values = Map::new();
    match module {
        PRAYERS => {
            let future = settings_repo::get(&conn, actor.user_id.0).await?.future_planning_enabled;
            let cols: Vec<String> = ["date", "fajr", "dhuhr", "asr", "maghrib", "isha"].iter().map(|s| s.to_string()).collect();
            let rows = app.engine.fetch_all(&conn, actor, PRAYERS, req.filter.as_ref(), Some(cols), ascending("date")).await?;
            let records: Vec<PrayerRecord> = rows.iter().filter_map(row_to_prayer).collect();
            for id in &req.metrics {
                let v = match id.as_str() {
                    metric::OVERVIEW => json!(analytics::overview(&records, today, future)),
                    metric::YEARLY_TREND => json!(analytics::yearly_trend(&records, today, future)),
                    metric::YEARS => json!(analytics::tracked_years(&records, today, future)),
                    metric::SUMMARY_DATE => json!(analytics::initial_summary_date(&records, today, future)),
                    metric::MISSING_DATES => json!(analytics::missing_dates(&records, today, future)),
                    _ => continue,
                };
                values.insert(id.clone(), v);
            }
        }
        SADAQAH => {
            let cols: Vec<String> = ["month", "salary", "sadaqah_rate", "planned_sadaqah", "payment_date"].iter().map(|s| s.to_string()).collect();
            let rows = app.engine.fetch_all(&conn, actor, SADAQAH, req.filter.as_ref(), Some(cols), ascending("month")).await?;
            let records: Vec<SadaqahRecord> = rows.iter().filter_map(row_to_sadaqah).collect();
            for id in &req.metrics {
                let v = match id.as_str() {
                    metric::SADAQAH_SUMMARY => json!(analytics::sadaqah_summary(&records)),
                    metric::YEARS => json!(analytics::sadaqah_years(&records)),
                    _ => continue,
                };
                values.insert(id.clone(), v);
            }
        }
        USERS => {
            let measures = [Measure { agg: Agg::Count, field: None, alias: "n".into() }];
            let rows = app.engine.aggregate(&conn, actor, USERS, &GroupBy::Field("role".into()), &measures, req.filter.as_ref()).await?;
            values.insert(metric::USERS_BY_ROLE.to_string(), Json::Array(rows.into_iter().map(Json::Object).collect()));
        }
        _ => {}
    }
    Ok(MetricsResponse { values })
}
