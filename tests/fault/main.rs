//! Failure handling: damaged files, bad input, missing pieces. Nothing may be half-saved.

#[path = "../support/mod.rs"]
mod support;

use backend::services::{backup, imports, query, records};
use backend::ServiceError;
use shared::modules::imports::ImportMode;
use shared::query::*;
use support::*;

#[tokio::test]
async fn restoring_names_that_are_not_ours_is_refused() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    for bad in ["../../etc/passwd", "backup-x.db", "", "notes.txt", "backup-20260101-000000-v3-zzzzzz.db"] {
        assert!(matches!(backup::admin_restore(&e.app, &a, bad, true).await, Err(ServiceError::NotFound)), "{bad}");
        assert!(backup::admin_path(&e.app, &a, bad).await.is_err(), "{bad}");
    }
    // a well-formed name that does not exist
    assert!(matches!(backup::admin_restore(&e.app, &a, "backup-20260101-000000-v3-aaaaaa.db", true).await, Err(ServiceError::NotFound)));
    assert!(
        matches!(backup::admin_restore(&e.app, &a, "backup-20260101-000000-v3-aaaaaa.db", false).await, Err(ServiceError::Validation(_))),
        "confirmation first"
    );
}

#[tokio::test]
async fn a_damaged_backup_file_is_refused_and_data_is_untouched() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [true; 5]).await;
    let good = backup::admin_create(&e.app, &a).await.unwrap();
    let dir = e.app.settings.backup_dir();
    let fake = format!("backup-20260101-000000-v{}-abcdef.db", database::latest_version());
    std::fs::write(dir.join(&fake), b"this is not a database at all").unwrap();
    let r = backup::admin_restore(&e.app, &a, &fake, true).await;
    assert!(r.is_err());
    assert_eq!(query::execute(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap().total, Some(1));
    assert!(backup::admin_restore(&e.app, &a, &good.name, true).await.is_ok(), "the real backup still restores");
}

#[tokio::test]
async fn a_backup_from_another_schema_version_is_refused() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let dir = e.app.settings.backup_dir();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("backup-20260101-000000-v1-abcdef.db"), b"x").unwrap();
    let r = backup::admin_restore(&e.app, &a, "backup-20260101-000000-v1-abcdef.db", true).await;
    assert!(matches!(r, Err(ServiceError::Conflict { .. })));
}

#[tokio::test]
async fn broken_csv_files_save_nothing() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let header = imports::template(&imports::Kind::Prayers);
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("binary", vec![0, 159, 146, 150, 0, 1, 2]),
        ("header only", header.clone().into_bytes()),
        ("wrong columns", b"a,b,c\n1,2,3\n".to_vec()),
        ("bad value in one row", format!("{header}2026-11-01,yes,yes,yes,yes,yes,\n2026-11-02,maybe,yes,yes,yes,yes,\n").into_bytes()),
        ("duplicate date in file", format!("{header}2026-11-01,yes,yes,yes,yes,yes,\n2026-11-01,no,no,no,no,no,\n").into_bytes()),
        ("impossible date", format!("{header}2026-13-45,yes,yes,yes,yes,yes,\n").into_bytes()),
    ];
    for (name, data) in files {
        let r = imports::commit(&e.app, &a, &imports::Kind::Prayers, ImportMode::Insert, &data).await;
        assert!(r.is_err(), "{name} must be refused");
    }
    assert_eq!(query::execute(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap().total, Some(0));
}

#[tokio::test]
async fn a_failed_write_leaves_no_partial_traces() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [true; 5]).await;
    let conn = e.app.db.conn().await.unwrap();
    let changes = database::scalar_i64(&conn, "SELECT COUNT(*) FROM change_log", ()).await.unwrap();
    let versions = database::scalar_i64(&conn, "SELECT version FROM data_versions WHERE module = 'prayers' AND owner_id = 0", ()).await.unwrap();
    let dup = records::create_prayer(&e.app, &a, day(date(2026, 11, 1), [false; 5]), None).await;
    assert!(matches!(dup, Err(ServiceError::Conflict { .. })));
    assert_eq!(database::scalar_i64(&conn, "SELECT COUNT(*) FROM change_log", ()).await.unwrap(), changes, "no change-log line without the change");
    assert_eq!(database::scalar_i64(&conn, "SELECT version FROM data_versions WHERE module = 'prayers' AND owner_id = 0", ()).await.unwrap(), versions);
}

#[tokio::test]
async fn invalid_settings_and_oversized_requests_are_refused() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let huge_in = FilterNode::rule("completed", Operator::In, Value::List((0..500).map(Value::Int).collect()));
    assert!(query::execute(&e.app, &a, "prayers", &QueryRequest { filter: Some(huge_in), ..QueryRequest::default() }).await.is_err());
    let long = "x".repeat(2_000);
    let s = QueryRequest { search: Some(SearchTerm { text: long, mode: SearchMode::Substring, fields: None }), ..QueryRequest::default() };
    assert!(query::execute(&e.app, &a, "prayers", &s).await.is_err());
}
