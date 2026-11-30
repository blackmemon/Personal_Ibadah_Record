//! Parallel requests against one database: optimistic locking, idempotency, set-up and isolation.

#[path = "../support/mod.rs"]
mod support;

use std::sync::Arc;

use backend::services::{account, query, records};
use backend::ServiceError;
use shared::auth::SetupRequest;
use shared::modules::prayers::PrayerInput;
use shared::query::QueryRequest;
use support::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_parallel_updates_with_the_same_version_only_one_wins() {
    let e = Arc::new(env().await);
    let a = Arc::new(admin(&e, "sara").await);
    let r = add_day(&e, &a, date(2026, 11, 1), [false; 5]).await;
    let mut tasks = Vec::new();
    for i in 0..6 {
        let (e, a, r) = (e.clone(), a.clone(), r.clone());
        tasks.push(tokio::spawn(async move {
            let mut input = PrayerInput::from(&r);
            input.notes = Some(format!("writer {i}"));
            records::update_prayer(&e.app, &a, r.id, Some(1), input).await
        }));
    }
    let results: Vec<_> = futures_join(tasks).await;
    let ok = results.iter().filter(|r| r.is_ok()).count();
    let stale = results.iter().filter(|r| matches!(r, Err(ServiceError::StaleVersion { .. }))).count();
    assert_eq!((ok, stale), (1, 5), "exactly one writer wins, the rest are told the record changed");
    assert_eq!(records::get_prayer(&e.app, &a, r.id).await.unwrap().row_version, 2);
}

async fn futures_join<T: Send + 'static>(tasks: Vec<tokio::task::JoinHandle<T>>) -> Vec<T> {
    let mut out = Vec::new();
    for t in tasks {
        out.push(t.await.unwrap());
    }
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_same_idempotency_key_creates_one_record() {
    let e = Arc::new(env().await);
    let a = Arc::new(admin(&e, "sara").await);
    let mut tasks = Vec::new();
    for _ in 0..8 {
        let (e, a) = (e.clone(), a.clone());
        tasks.push(tokio::spawn(async move { records::create_prayer(&e.app, &a, day(date(2026, 11, 1), [true; 5]), Some("key-1")).await }));
    }
    let results = futures_join(tasks).await;
    assert!(results.iter().any(|r| r.is_ok()));
    let total = query::execute(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap().total;
    assert_eq!(total, Some(1), "never two records for one key");
    // replay: same key and body returns the stored record; a different body conflicts
    let again = records::create_prayer(&e.app, &a, day(date(2026, 11, 1), [true; 5]), Some("key-1")).await.unwrap();
    assert_eq!(again.date, date(2026, 11, 1));
    let different = records::create_prayer(&e.app, &a, day(date(2026, 11, 2), [true; 5]), Some("key-1")).await;
    assert!(matches!(different, Err(ServiceError::Conflict { code: "conflict", .. })));
    let fresh = records::create_prayer(&e.app, &a, day(date(2026, 11, 2), [true; 5]), Some("key-2")).await;
    assert!(fresh.is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parallel_setup_creates_exactly_one_administrator() {
    let e = Arc::new(env().await);
    let mut tasks = Vec::new();
    for i in 0..6 {
        let e = e.clone();
        tasks.push(tokio::spawn(async move {
            account::setup(&e.app, SetupRequest { username: format!("root{i}"), password: PASSWORD.into() }, None).await.is_ok()
        }));
    }
    let wins = futures_join(tasks).await.into_iter().filter(|w| *w).count();
    assert_eq!(wins, 1);
    let conn = e.app.db.conn().await.unwrap();
    assert_eq!(database::scalar_i64(&conn, "SELECT COUNT(*) FROM users", ()).await.unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn people_writing_in_parallel_stay_isolated() {
    let e = Arc::new(env().await);
    let adm = admin(&e, "root").await;
    let mut people = Vec::new();
    for n in 0..4 {
        people.push(Arc::new(member(&e, &adm, &format!("user{n}")).await));
    }
    let mut tasks = Vec::new();
    for (n, p) in people.iter().enumerate() {
        for d in 1..=10 {
            let (e, p) = (e.clone(), p.clone());
            tasks.push(tokio::spawn(async move { records::create_prayer(&e.app, &p, day(date(2026, 10, d), [n % 2 == 0; 5]), None).await.is_ok() }));
        }
    }
    assert!(futures_join(tasks).await.into_iter().all(|ok| ok));
    for (n, p) in people.iter().enumerate() {
        let r = query::execute(&e.app, p, "prayers", &QueryRequest { totals: true, ..QueryRequest::default() }).await.unwrap();
        assert_eq!(r.total, Some(10));
        assert_eq!(r.totals.unwrap()["completed"], serde_json::json!(if n % 2 == 0 { 50 } else { 0 }), "person {n} sees only their own numbers");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reads_keep_working_while_writes_happen() {
    let e = Arc::new(env().await);
    let a = Arc::new(admin(&e, "sara").await);
    let writer = {
        let (e, a) = (e.clone(), a.clone());
        tokio::spawn(async move {
            for d in 1..=25 {
                records::create_prayer(&e.app, &a, day(date(2026, 9, d), [true; 5]), None).await.unwrap();
            }
        })
    };
    let reader = {
        let (e, a) = (e.clone(), a.clone());
        tokio::spawn(async move {
            let mut last = 0;
            for _ in 0..25 {
                let t = query::execute(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap().total.unwrap();
                assert!(t >= last, "counts never go backwards");
                last = t;
            }
        })
    };
    writer.await.unwrap();
    reader.await.unwrap();
}
