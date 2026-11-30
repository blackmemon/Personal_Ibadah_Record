use chrono::NaiveDate;
use database::{params, Connection, DbError, Row};
use shared::modules::prayers::{PrayerInput, PrayerRecord};

use super::parse_date;
use crate::core::{ServiceError, ServiceResult};

const COLUMNS: &str = "id, prayer_date, fajr, dhuhr, asr, maghrib, isha, notes, row_version";

fn from_row(row: &Row) -> ServiceResult<PrayerRecord> {
    Ok(PrayerRecord {
        id: row.get(0)?,
        date: parse_date(&row.get::<String>(1)?)?,
        fajr: row.get::<i64>(2)? == 1,
        dhuhr: row.get::<i64>(3)? == 1,
        asr: row.get::<i64>(4)? == 1,
        maghrib: row.get::<i64>(5)? == 1,
        isha: row.get::<i64>(6)? == 1,
        notes: row.get(7)?,
        row_version: row.get(8)?,
    })
}

pub async fn find(conn: &Connection, user_id: i64, id: i64) -> ServiceResult<Option<PrayerRecord>> {
    let mut rows = conn.query(&format!("SELECT {COLUMNS} FROM prayer_records WHERE id = ?1 AND user_id = ?2"), params![id, user_id]).await?;
    match rows.next().await? {
        Some(r) => Ok(Some(from_row(&r)?)),
        None => Ok(None),
    }
}

pub async fn existing_dates(conn: &Connection, user_id: i64) -> ServiceResult<Vec<NaiveDate>> {
    let mut rows = conn.query("SELECT prayer_date FROM prayer_records WHERE user_id = ?1 ORDER BY prayer_date", params![user_id]).await?;
    let mut out = Vec::new();
    while let Some(r) = rows.next().await? {
        out.push(parse_date(&r.get::<String>(0)?)?);
    }
    Ok(out)
}

pub async fn insert(conn: &Connection, user_id: i64, r: &PrayerInput, now: &str) -> ServiceResult<i64> {
    conn.execute(
        "INSERT INTO prayer_records
            (user_id, prayer_date, fajr, dhuhr, asr, maghrib, isha, notes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
        params![user_id, r.date.to_string(), r.fajr as i64, r.dhuhr as i64, r.asr as i64, r.maghrib as i64, r.isha as i64, r.notes.clone(), now],
    )
    .await
    .map_err(|e| match DbError::from(e) {
        DbError::Duplicate => ServiceError::duplicate(format!("A record already exists for {}.", r.date.format("%B %-d, %Y"))),
        other => other.into(),
    })?;
    Ok(conn.last_insert_rowid())
}

/// Update only when `row_version` still matches. False means somebody else changed it first.
pub async fn update(conn: &Connection, user_id: i64, id: i64, expected: i64, r: &PrayerInput, now: &str) -> ServiceResult<bool> {
    let changed = conn
        .execute(
            "UPDATE prayer_records SET prayer_date = ?1, fajr = ?2, dhuhr = ?3, asr = ?4, maghrib = ?5, isha = ?6,
                    notes = ?7, updated_at = ?8, row_version = row_version + 1
             WHERE id = ?9 AND user_id = ?10 AND row_version = ?11",
            params![
                r.date.to_string(),
                r.fajr as i64,
                r.dhuhr as i64,
                r.asr as i64,
                r.maghrib as i64,
                r.isha as i64,
                r.notes.clone(),
                now,
                id,
                user_id,
                expected
            ],
        )
        .await
        .map_err(|e| match DbError::from(e) {
            DbError::Duplicate => ServiceError::duplicate(format!("A record already exists for {}.", r.date.format("%B %-d, %Y"))),
            other => other.into(),
        })?;
    Ok(changed == 1)
}

pub async fn delete(conn: &Connection, user_id: i64, id: i64, expected: i64) -> ServiceResult<bool> {
    Ok(conn.execute("DELETE FROM prayer_records WHERE id = ?1 AND user_id = ?2 AND row_version = ?3", params![id, user_id, expected]).await? == 1)
}

pub async fn delete_all(conn: &Connection, user_id: i64) -> ServiceResult<u64> {
    Ok(conn.execute("DELETE FROM prayer_records WHERE user_id = ?1", params![user_id]).await?)
}

/// Insert or overwrite one imported row inside the caller's transaction. Returns `true` when it replaced a row.
pub async fn upsert(conn: &Connection, user_id: i64, r: &PrayerInput, replace: bool, now: &str) -> ServiceResult<bool> {
    let exists = {
        let mut rows = conn.query("SELECT 1 FROM prayer_records WHERE user_id = ?1 AND prayer_date = ?2", params![user_id, r.date.to_string()]).await?;
        rows.next().await?.is_some()
    };
    if exists && !replace {
        return Err(ServiceError::duplicate(format!("A record already exists for {}.", r.date.format("%B %-d, %Y"))));
    }
    conn.execute(
        "INSERT INTO prayer_records
            (user_id, prayer_date, fajr, dhuhr, asr, maghrib, isha, notes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
         ON CONFLICT(user_id, prayer_date) DO UPDATE SET
            fajr = excluded.fajr, dhuhr = excluded.dhuhr, asr = excluded.asr, maghrib = excluded.maghrib,
            isha = excluded.isha, notes = excluded.notes, updated_at = excluded.updated_at,
            row_version = prayer_records.row_version + 1",
        params![user_id, r.date.to_string(), r.fajr as i64, r.dhuhr as i64, r.asr as i64, r.maghrib as i64, r.isha as i64, r.notes.clone(), now],
    )
    .await?;
    Ok(exists)
}
