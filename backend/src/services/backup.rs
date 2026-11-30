//! Backup and restore using SQLite's `VACUUM INTO` (a consistent snapshot of the live file).

use std::path::PathBuf;

use auth::Actor;
use chrono::{NaiveDateTime, TimeZone, Utc};
use database::{latest_version, params, scalar_i64};
use rand::RngCore;
use shared::modules::backup::BackupInfo;
use shared::modules::users::perm;
use shared::time::{parse_rfc3339, to_rfc3339};

use super::require;
use crate::audit;
use crate::core::{App as AppState, ServiceError as AppError, ServiceResult as AppResult};

pub const AUTO_KEEP: usize = 7;

/// `backup-YYYYMMDD-HHMMSS-v<schema>-<6 hex>.db` or the same with an `auto-` prefix.
pub fn parse_name(name: &str) -> Option<(bool, NaiveDateTime, i64)> {
    let stem = name.strip_suffix(".db")?;
    let (auto, rest) = if let Some(r) = stem.strip_prefix("backup-") { (false, r) } else { (true, stem.strip_prefix("auto-")?) };
    let parts: Vec<&str> = rest.split('-').collect();
    if parts.len() != 4 {
        return None;
    }
    let (date, time, ver, tag) = (parts[0], parts[1], parts[2], parts[3]);
    if date.len() != 8 || time.len() != 6 || tag.len() != 6 {
        return None;
    }
    if !tag.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)) {
        return None;
    }
    let version: i64 = ver.strip_prefix('v')?.parse().ok()?;
    let stamp = NaiveDateTime::parse_from_str(&format!("{date}{time}"), "%Y%m%d%H%M%S").ok()?;
    Some((auto, stamp, version))
}

pub fn path_for(state: &AppState, name: &str) -> AppResult<PathBuf> {
    if parse_name(name).is_none() {
        return Err(AppError::NotFound);
    }
    let path = state.settings.backup_dir().join(name);
    if path.is_file() {
        Ok(path)
    } else {
        Err(AppError::NotFound)
    }
}

fn info_for(state: &AppState, name: &str) -> Option<BackupInfo> {
    let (_, stamp, version) = parse_name(name)?;
    let size = std::fs::metadata(state.settings.backup_dir().join(name)).ok()?.len();
    Some(BackupInfo { name: name.to_string(), size_bytes: size, created_at: to_rfc3339(Utc.from_utc_datetime(&stamp)), schema_version: version })
}

pub fn list(state: &AppState) -> AppResult<Vec<BackupInfo>> {
    let dir = state.settings.backup_dir();
    let mut out = Vec::new();
    if dir.is_dir() {
        for entry in std::fs::read_dir(dir).map_err(|e| AppError::Internal(e.to_string()))? {
            let entry = entry.map_err(|e| AppError::Internal(e.to_string()))?;
            if let Some(info) = entry.file_name().to_str().and_then(|n| info_for(state, n)) {
                out.push(info);
            }
        }
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(out)
}

/// Write a new snapshot. `auto` backups use a different prefix so pruning never touches manual ones.
pub async fn create(state: &AppState, auto: bool) -> AppResult<BackupInfo> {
    let dir = state.settings.backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Internal(e.to_string()))?;
    let mut tag = [0u8; 3];
    rand::rngs::OsRng.fill_bytes(&mut tag);
    let version = state.db.schema_version().await?;
    let name = format!(
        "{}-{}-v{}-{:02x}{:02x}{:02x}.db",
        if auto { "auto" } else { "backup" },
        state.clock.now().format("%Y%m%d-%H%M%S"),
        version,
        tag[0],
        tag[1],
        tag[2]
    );
    let path = dir.join(&name);
    let conn = state.db.conn().await?;
    conn.execute("VACUUM INTO ?1", params![path.to_string_lossy().to_string()]).await?;
    info_for(state, &name).ok_or_else(|| AppError::Internal("backup file missing after creation".into()))
}

/// Keep only the newest `keep` automatic backups.
pub fn prune_auto(state: &AppState, keep: usize) -> AppResult<usize> {
    let mut autos: Vec<BackupInfo> = list(state)?.into_iter().filter(|b| parse_name(&b.name).is_some_and(|p| p.0)).collect();
    autos.sort_by(|a, b| b.name.cmp(&a.name));
    let mut removed = 0;
    for old in autos.into_iter().skip(keep) {
        if std::fs::remove_file(state.settings.backup_dir().join(&old.name)).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Make an automatic backup if the newest one is older than 24 hours.
pub async fn auto_backup_if_due(state: &AppState) -> AppResult<Option<BackupInfo>> {
    let newest = list(state)?.into_iter().filter(|b| parse_name(&b.name).is_some_and(|p| p.0)).filter_map(|b| parse_rfc3339(&b.created_at)).max();
    let due = newest.is_none_or(|t| state.clock.now() - t >= chrono::Duration::hours(24));
    if !due {
        return Ok(None);
    }
    let info = create(state, true).await?;
    prune_auto(state, AUTO_KEEP)?;
    Ok(Some(info))
}

/// Replace all application data with the contents of a backup.
/// A safety backup is taken first. Everyone is signed out afterwards.
pub async fn restore(state: &AppState, name: &str) -> AppResult<BackupInfo> {
    let path = path_for(state, name)?;
    let (_, _, version) = parse_name(name).ok_or(AppError::NotFound)?;
    if version != latest_version() {
        return Err(AppError::conflict("This backup was made by a different version of the database and cannot be restored."));
    }
    let safety = create(state, false).await?;

    let conn = state.db.conn().await?;
    conn.execute("ATTACH DATABASE ?1 AS bk", params![path.to_string_lossy().to_string()]).await?;
    let result = restore_attached(&conn).await;
    let _ = conn.execute("DETACH DATABASE bk", ()).await;
    result?;
    state.engine.cache().clear();
    Ok(safety)
}

async fn restore_attached(conn: &database::Connection) -> AppResult<()> {
    let bk_version = scalar_i64(conn, "SELECT COALESCE(MAX(version), 0) FROM bk.schema_migrations", ())
        .await
        .map_err(|_| AppError::conflict("This file is not a valid backup."))?;
    if bk_version != latest_version() {
        return Err(AppError::conflict("This backup was made by a different version of the database and cannot be restored."));
    }
    let admins = scalar_i64(conn, "SELECT COUNT(*) FROM bk.users WHERE role = 'admin' AND active = 1", ()).await?;
    if admins < 1 {
        return Err(AppError::conflict("This backup has no active administrator, so restoring it would lock everyone out."));
    }
    let tx = conn.transaction().await?;
    for table in ["sessions", "recovery_codes", "saved_queries", "prayer_records", "sadaqah_records", "app_settings", "users"] {
        tx.execute(&format!("DELETE FROM main.{table}"), ()).await?;
    }
    // same schema version, so identical column order
    for table in ["users", "recovery_codes", "prayer_records", "sadaqah_records", "app_settings", "saved_queries"] {
        tx.execute(&format!("INSERT INTO main.{table} SELECT * FROM bk.{table}"), ()).await?;
    }
    tx.execute("UPDATE data_versions SET version = version + 1", ()).await?;
    tx.commit().await?;
    Ok(())
}

// ---------------- admin use cases ----------------

pub async fn admin_list(app: &AppState, actor: &Actor) -> AppResult<Vec<BackupInfo>> {
    require(actor, perm::BACKUP)?;
    list(app)
}

pub async fn admin_create(app: &AppState, actor: &Actor) -> AppResult<BackupInfo> {
    require(actor, perm::BACKUP)?;
    let info = create(app, false).await?;
    audit::log(app, Some(actor), "backup_created", "ok", None, &info.name).await;
    Ok(info)
}

pub async fn admin_restore(app: &AppState, actor: &Actor, name: &str, confirmed: bool) -> AppResult<BackupInfo> {
    require(actor, perm::BACKUP)?;
    if !confirmed {
        return Err(AppError::validation("confirm", "Restoring replaces all current data. Confirm to continue."));
    }
    let safety = restore(app, name).await?;
    audit::log(app, Some(actor), "backup_restored", "ok", None, name).await;
    Ok(safety)
}

pub async fn admin_path(app: &AppState, actor: &Actor, name: &str) -> AppResult<PathBuf> {
    require(actor, perm::BACKUP)?;
    path_for(app, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_parsing_accepts_only_our_pattern() {
        assert!(parse_name("backup-20261128-063500-v2-ab12cd.db").is_some());
        assert!(parse_name("auto-20261128-063500-v2-ab12cd.db").unwrap().0);
        for bad in [
            "../etc/passwd",
            "backup-20261128-063500-v2-ab12cd.db/../x",
            "backup-20261128-063500-v2-ab12cd.sqlite",
            "backup-2026112-063500-v2-ab12cd.db",
            "backup-20261128-063500-2-ab12cd.db",
            "backup-20261128-063500-v2-ZZ12cd.db",
            "other-20261128-063500-v2-ab12cd.db",
            "backup-20261340-063500-v2-ab12cd.db",
            "",
        ] {
            assert!(parse_name(bad).is_none(), "{bad}");
        }
    }
}
