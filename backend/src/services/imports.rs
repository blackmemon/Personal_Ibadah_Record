//! CSV import: strict parsing, a preview of every row, and an all-or-nothing commit.

use std::collections::HashSet;

use auth::Actor;
use query_engine::cache::bump_version;
use shared::modules::imports::{ImportMode, ImportPreview, ImportResult, PreviewRow, PreviewStatus};
use shared::modules::prayers::PrayerInput;
use shared::modules::sadaqah::SadaqahInput;
use shared::modules::users::perm;

use super::require;
use crate::audit;
use crate::core::{App, ServiceError, ServiceResult};
use crate::domain::csvio::{self, ParsedCsv};
use crate::modules::{PRAYERS, SADAQAH};
use crate::repositories::{outbox, prayers, sadaqah, settings};

const MAX_PREVIEW_ROWS: usize = 200;

fn preview_of<T>(parsed: &ParsedCsv<T>, key_of: impl Fn(&T) -> String, existing: &HashSet<String>, mode: ImportMode) -> ImportPreview {
    let mut rows = Vec::new();
    let (mut new_rows, mut replace_rows, mut error_rows) = (0u32, 0u32, 0u32);
    for row in &parsed.rows {
        let (key, status, message) = match &row.record {
            Err(msg) => (String::new(), PreviewStatus::Error, Some(msg.clone())),
            Ok(item) => {
                let key = key_of(item);
                if existing.contains(&key) {
                    match mode {
                        ImportMode::Insert => (key, PreviewStatus::Error, Some("Already exists. Use Replace to overwrite it.".to_string())),
                        ImportMode::Replace => (key, PreviewStatus::Replace, None),
                    }
                } else {
                    (key, PreviewStatus::New, None)
                }
            }
        };
        match status {
            PreviewStatus::New => new_rows += 1,
            PreviewStatus::Replace => replace_rows += 1,
            PreviewStatus::Error => error_rows += 1,
        }
        rows.push(PreviewRow { line: row.line, key, status, message });
    }
    rows.sort_by_key(|r| (r.status != PreviewStatus::Error, r.line));
    rows.truncate(MAX_PREVIEW_ROWS);
    let total = parsed.rows.len() as u32;
    ImportPreview {
        file_error: parsed.file_error.clone(),
        total_rows: total,
        new_rows,
        replace_rows,
        error_rows,
        rows,
        can_commit: parsed.file_error.is_none() && total > 0 && error_rows == 0,
    }
}

pub enum Kind {
    Prayers,
    Sadaqah,
}

impl Kind {
    pub fn parse(text: &str) -> Option<Kind> {
        match text {
            "prayers" => Some(Kind::Prayers),
            "sadaqah" => Some(Kind::Sadaqah),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Kind::Prayers => "prayers",
            Kind::Sadaqah => "sadaqah",
        }
    }
}

struct Analysis {
    preview: ImportPreview,
    prayers: Vec<PrayerInput>,
    sadaqah: Vec<SadaqahInput>,
}

async fn analyze(app: &App, actor: &Actor, kind: &Kind, mode: ImportMode, data: &[u8]) -> ServiceResult<Analysis> {
    let conn = app.db.conn().await?;
    let uid = actor.user_id.0;
    match kind {
        Kind::Prayers => {
            let future = settings::get(&conn, uid).await?.future_planning_enabled;
            let parsed = csvio::parse_prayers(data, app.clock.latest_possible_today(), future);
            let existing: HashSet<String> = prayers::existing_dates(&conn, uid).await?.into_iter().map(|d| d.to_string()).collect();
            let preview = preview_of(&parsed, |r: &PrayerInput| r.date.to_string(), &existing, mode);
            Ok(Analysis { preview, prayers: parsed.records().into_iter().cloned().collect(), sadaqah: vec![] })
        }
        Kind::Sadaqah => {
            let parsed = csvio::parse_sadaqah(data);
            let existing: HashSet<String> = sadaqah::existing_months(&conn, uid).await?.into_iter().map(|d| d.to_string()).collect();
            let preview = preview_of(&parsed, |r: &SadaqahInput| r.month.to_string(), &existing, mode);
            Ok(Analysis { preview, prayers: vec![], sadaqah: parsed.records().into_iter().cloned().collect() })
        }
    }
}

pub async fn preview(app: &App, actor: &Actor, kind: &Kind, mode: ImportMode, data: &[u8]) -> ServiceResult<ImportPreview> {
    require(actor, perm::DATA_IO)?;
    Ok(analyze(app, actor, kind, mode, data).await?.preview)
}

/// All or nothing: one bad row means nothing is saved.
pub async fn commit(app: &App, actor: &Actor, kind: &Kind, mode: ImportMode, data: &[u8]) -> ServiceResult<ImportResult> {
    require(actor, perm::DATA_IO)?;
    let a = analyze(app, actor, kind, mode, data).await?;
    let p = &a.preview;
    if let Some(e) = &p.file_error {
        return Err(ServiceError::validation("file", format!("Nothing was imported. {e}")));
    }
    if p.total_rows == 0 {
        return Err(ServiceError::validation("file", "Nothing was imported. The file has no rows."));
    }
    if p.error_rows > 0 {
        return Err(ServiceError::validation("file", format!("Nothing was imported. {} row(s) have errors. Fix them and upload again.", p.error_rows)));
    }
    let replace = mode == ImportMode::Replace;
    let now = app.clock.now_text();
    let conn = app.db.conn().await?;
    let tx = conn.transaction().await?;
    let (mut inserted, mut replaced) = (0u32, 0u32);
    let uid = actor.user_id.0;
    match kind {
        Kind::Prayers => {
            for r in &a.prayers {
                if prayers::upsert(&tx, uid, r, replace, &now).await? {
                    replaced += 1
                } else {
                    inserted += 1
                }
            }
            bump_version(&tx, PRAYERS, uid).await?;
        }
        Kind::Sadaqah => {
            for r in &a.sadaqah {
                if sadaqah::upsert(&tx, uid, r, replace, &now).await? {
                    replaced += 1
                } else {
                    inserted += 1
                }
            }
            bump_version(&tx, SADAQAH, uid).await?;
        }
    }
    outbox::emit(&tx, &now, "import.committed", kind.name(), Some(uid), &format!("{{\"inserted\":{inserted},\"replaced\":{replaced}}}")).await?;
    tx.commit().await?;
    audit::log(app, Some(actor), "import", "ok", None, &format!("{}: {inserted} added, {replaced} replaced", kind.name())).await;
    Ok(ImportResult { inserted, replaced })
}

pub fn template(kind: &Kind) -> String {
    match kind {
        Kind::Prayers => format!("{}\n", csvio::PRAYER_HEADER.join(",")),
        Kind::Sadaqah => format!("{}\n", csvio::SADAQAH_HEADER.join(",")),
    }
}
