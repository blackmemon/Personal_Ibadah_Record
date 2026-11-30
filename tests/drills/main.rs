//! Recovery drills: the backup really restores, also on a "different machine".

#[path = "../support/mod.rs"]
mod support;

use backend::services::{account, backup, query, records};
use backend::App;
use configs::Settings;
use shared::auth::LoginRequest;
use shared::query::QueryRequest;
use support::*;

#[tokio::test]
async fn backup_then_damage_then_restore() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    for d in 1..=3 {
        add_day(&e, &a, date(2026, 11, d), [true; 5]).await;
    }
    let snap = backup::admin_create(&e.app, &a).await.unwrap();
    assert!(snap.size_bytes > 0 && snap.schema_version == database::latest_version());
    records::clear_own_data(&e.app, &a).await.unwrap();
    add_day(&e, &a, date(2026, 11, 20), [false; 5]).await;
    let (_, session) = account::login(&e.app, LoginRequest { username: "sara".into(), password: PASSWORD.into() }, None, None).await.unwrap();
    let safety = backup::admin_restore(&e.app, &a, &snap.name, true).await.unwrap();
    assert!(backup::list(&e.app).unwrap().iter().any(|b| b.name == safety.name), "a safety backup of the damaged state is kept");
    let r = query::execute(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap();
    assert_eq!(r.total, Some(3), "the cache was cleared, so the restored rows show immediately");
    let conn = e.app.db.conn().await.unwrap();
    let live = auth::sessions::authenticate(&conn, &e.app.settings, &e.app.clock, &session.token).await;
    assert!(live.is_err(), "everyone is signed out after a restore");
    assert!(
        account::login(&e.app, LoginRequest { username: "sara".into(), password: PASSWORD.into() }, None, None).await.is_ok(),
        "accounts came back from the backup"
    );
}

#[tokio::test]
async fn a_backup_file_opens_as_a_new_installation() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [true, true, false, false, false]).await;
    let snap = backup::admin_create(&e.app, &a).await.unwrap();
    // "another machine": a fresh data folder whose database file is the backup
    let dir = std::env::temp_dir().join(format!("ibadah-drill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let settings = Settings::new(dir.clone(), dir.join("dist"));
    std::fs::copy(e.app.settings.backup_dir().join(&snap.name), settings.db_path()).unwrap();
    let fresh = App::open(settings).await.unwrap();
    let actor = account::actor_for_user(&fresh, a.user_id.0, "drill").await.unwrap();
    let r = query::execute(&fresh, &actor, "prayers", &QueryRequest::default()).await.unwrap();
    assert_eq!(r.total, Some(1));
    assert_eq!(r.rows[0]["completed"], serde_json::json!(2));
    assert!(account::login(&fresh, LoginRequest { username: "sara".into(), password: PASSWORD.into() }, None, None).await.is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn migrations_are_idempotent_on_an_existing_database() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [true; 5]).await;
    e.app.db.migrate().await.unwrap();
    e.app.db.migrate().await.unwrap();
    assert_eq!(e.app.db.schema_version().await.unwrap(), database::latest_version());
    assert_eq!(query::execute(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap().total, Some(1));
}
