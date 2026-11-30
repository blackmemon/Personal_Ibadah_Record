use chrono::NaiveDate;
use database::{params, Connection, DbError, Row};
use shared::modules::sadaqah::{SadaqahInput, SadaqahRecord};

use super::parse_date;
use crate::core::{ServiceError, ServiceResult};

const COLUMNS: &str = "id, month, salary, sadaqah_rate, planned_sadaqah, payment_date, notes, row_version";

fn from_row(row: &Row) -> ServiceResult<SadaqahRecord> {
    let payment: Option<String> = row.get(5)?;
    Ok(SadaqahRecord {
        id: row.get(0)?,
        month: parse_date(&row.get::<String>(1)?)?,
        salary: row.get(2)?,
        sadaqah_rate: row.get(3)?,
        planned_sadaqah: row.get(4)?,
        payment_date: payment.as_deref().map(parse_date).transpose()?,
        notes: row.get(6)?,
        row_version: row.get(7)?,
    })
}

fn month_conflict(month: NaiveDate) -> ServiceError {
    ServiceError::duplicate(format!("A sadaqah record already exists for {}.", month.format("%B %Y")))
}

pub async fn find(conn: &Connection, user_id: i64, id: i64) -> ServiceResult<Option<SadaqahRecord>> {
    let mut rows = conn.query(&format!("SELECT {COLUMNS} FROM sadaqah_records WHERE id = ?1 AND user_id = ?2"), params![id, user_id]).await?;
    match rows.next().await? {
        Some(r) => Ok(Some(from_row(&r)?)),
        None => Ok(None),
    }
}

pub async fn existing_months(conn: &Connection, user_id: i64) -> ServiceResult<Vec<NaiveDate>> {
    let mut rows = conn.query("SELECT month FROM sadaqah_records WHERE user_id = ?1 ORDER BY month", params![user_id]).await?;
    let mut out = Vec::new();
    while let Some(r) = rows.next().await? {
        out.push(parse_date(&r.get::<String>(0)?)?);
    }
    Ok(out)
}

pub async fn insert(conn: &Connection, user_id: i64, r: &SadaqahInput, now: &str) -> ServiceResult<i64> {
    conn.execute(
        "INSERT INTO sadaqah_records
            (user_id, month, salary, sadaqah_rate, planned_sadaqah, payment_date, notes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![user_id, r.month.to_string(), r.salary, r.sadaqah_rate, r.planned_sadaqah, r.payment_date.map(|d| d.to_string()), r.notes.clone(), now],
    )
    .await
    .map_err(|e| match DbError::from(e) {
        DbError::Duplicate => month_conflict(r.month),
        other => other.into(),
    })?;
    Ok(conn.last_insert_rowid())
}

pub async fn update(conn: &Connection, user_id: i64, id: i64, expected: i64, r: &SadaqahInput, now: &str) -> ServiceResult<bool> {
    let changed = conn
        .execute(
            "UPDATE sadaqah_records SET month = ?1, salary = ?2, sadaqah_rate = ?3, planned_sadaqah = ?4,
                    payment_date = ?5, notes = ?6, updated_at = ?7, row_version = row_version + 1
             WHERE id = ?8 AND user_id = ?9 AND row_version = ?10",
            params![
                r.month.to_string(),
                r.salary,
                r.sadaqah_rate,
                r.planned_sadaqah,
                r.payment_date.map(|d| d.to_string()),
                r.notes.clone(),
                now,
                id,
                user_id,
                expected
            ],
        )
        .await
        .map_err(|e| match DbError::from(e) {
            DbError::Duplicate => month_conflict(r.month),
            other => other.into(),
        })?;
    Ok(changed == 1)
}

pub async fn delete(conn: &Connection, user_id: i64, id: i64, expected: i64) -> ServiceResult<bool> {
    Ok(conn.execute("DELETE FROM sadaqah_records WHERE id = ?1 AND user_id = ?2 AND row_version = ?3", params![id, user_id, expected]).await? == 1)
}

pub async fn delete_all(conn: &Connection, user_id: i64) -> ServiceResult<u64> {
    Ok(conn.execute("DELETE FROM sadaqah_records WHERE user_id = ?1", params![user_id]).await?)
}

pub async fn upsert(conn: &Connection, user_id: i64, r: &SadaqahInput, replace: bool, now: &str) -> ServiceResult<bool> {
    let exists = {
        let mut rows = conn.query("SELECT 1 FROM sadaqah_records WHERE user_id = ?1 AND month = ?2", params![user_id, r.month.to_string()]).await?;
        rows.next().await?.is_some()
    };
    if exists && !replace {
        return Err(month_conflict(r.month));
    }
    conn.execute(
        "INSERT INTO sadaqah_records
            (user_id, month, salary, sadaqah_rate, planned_sadaqah, payment_date, notes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
         ON CONFLICT(user_id, month) DO UPDATE SET
            salary = excluded.salary, sadaqah_rate = excluded.sadaqah_rate, planned_sadaqah = excluded.planned_sadaqah,
            payment_date = excluded.payment_date, notes = excluded.notes, updated_at = excluded.updated_at,
            row_version = sadaqah_records.row_version + 1",
        params![user_id, r.month.to_string(), r.salary, r.sadaqah_rate, r.planned_sadaqah, r.payment_date.map(|d| d.to_string()), r.notes.clone(), now],
    )
    .await?;
    Ok(exists)
}
