use database::{params, Connection};
use shared::modules::calendar::WeekStart;
use shared::modules::settings::Settings;

use crate::core::ServiceResult;

pub async fn get(conn: &Connection, user_id: i64) -> ServiceResult<Settings> {
    let mut s = Settings::default();
    let mut rows = conn.query("SELECT key, value FROM app_settings WHERE user_id = ?1", params![user_id]).await?;
    while let Some(row) = rows.next().await? {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        match key.as_str() {
            "default_view_year" => s.default_view_year = value.parse().ok(),
            "week_starts_on" => {
                if let Some(w) = WeekStart::parse(&value) {
                    s.week_starts_on = w;
                }
            }
            "future_planning_enabled" => s.future_planning_enabled = value == "true",
            "currency_symbol" => s.currency_symbol = value,
            _ => {}
        }
    }
    Ok(s)
}

pub async fn put(conn: &Connection, user_id: i64, s: &Settings) -> ServiceResult<()> {
    let pairs = [
        ("default_view_year", s.default_view_year.map(|y| y.to_string()).unwrap_or_else(|| "all".to_string())),
        ("week_starts_on", s.week_starts_on.as_str().to_string()),
        ("future_planning_enabled", s.future_planning_enabled.to_string()),
        ("currency_symbol", s.currency_symbol.trim().to_string()),
    ];
    for (key, value) in pairs {
        conn.execute(
            "INSERT INTO app_settings (user_id, key, value) VALUES (?1, ?2, ?3)
             ON CONFLICT(user_id, key) DO UPDATE SET value = excluded.value",
            params![user_id, key, value],
        )
        .await?;
    }
    Ok(())
}

pub async fn delete_all(conn: &Connection, user_id: i64) -> ServiceResult<()> {
    conn.execute("DELETE FROM app_settings WHERE user_id = ?1", params![user_id]).await?;
    Ok(())
}
