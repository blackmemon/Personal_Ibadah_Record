//! Background jobs, outbox and scheduled housekeeping.

#[path = "../support/mod.rs"]
mod support;

use backend::exports::{self, ExportOutcome};
use backend::services::{backup, query, records};
use backend::{jobs, outbox, ServiceError};
use database::params;
use shared::jobs::JobStatus;
use shared::modules::dashboard::metric;
use shared::query::*;
use support::*;

#[tokio::test]
async fn small_exports_are_inline_and_formula_safe() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let mut r = day(date(2026, 11, 1), [true; 5]);
    r.notes = Some("=HYPERLINK(\"http://x\")".into());
    records::create_prayer(&e.app, &a, r, None).await.unwrap();
    match exports::request(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap() {
        ExportOutcome::Ready { file_name, csv } => {
            assert_eq!(file_name, "prayer-records.csv");
            assert!(csv.starts_with("date,"), "{csv}");
            assert!(csv.contains("'=HYPERLINK") && !csv.contains(",=HYPERLINK"), "formulas are neutralised: {csv}");
        }
        ExportOutcome::Accepted(_) => panic!("one row is not a job"),
    }
}

#[tokio::test]
async fn queued_export_runs_in_the_worker_and_is_downloadable() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    for d in 1..=5 {
        add_day(&e, &a, date(2026, 11, d), [true; 5]).await;
    }
    let accepted = jobs::enqueue_export(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap();
    assert_eq!(jobs::get(&e.app, &a, &accepted.job_id.0).await.unwrap().status, JobStatus::Queued);
    assert!(matches!(jobs::result(&e.app, &a, &accepted.job_id.0).await, Err(ServiceError::NotFound)), "nothing to download yet");
    assert_eq!(jobs::run_pending(&e.app).await.unwrap(), 1);
    let view = jobs::get(&e.app, &a, &accepted.job_id.0).await.unwrap();
    assert_eq!(view.status, JobStatus::Succeeded);
    assert!(view.result_url.is_some());
    let (name, text) = jobs::result(&e.app, &a, &accepted.job_id.0).await.unwrap();
    assert_eq!(name, "prayer-records.csv");
    assert_eq!(text.lines().count(), 6);
    assert_eq!(jobs::run_pending(&e.app).await.unwrap(), 0, "a finished job never runs twice");
}

#[tokio::test]
async fn failing_jobs_say_failed_and_waiting_jobs_can_be_cancelled() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let forbidden = jobs::enqueue_export(&e.app, &sara, "audit_log", &QueryRequest::default()).await.unwrap();
    jobs::run_pending(&e.app).await.unwrap();
    let v = jobs::get(&e.app, &sara, &forbidden.job_id.0).await.unwrap();
    assert_eq!(v.status, JobStatus::Failed);
    assert!(v.error.unwrap().contains("permission"));
    assert!(v.result_url.is_none());
    let queued = jobs::enqueue_export(&e.app, &sara, "prayers", &QueryRequest::default()).await.unwrap();
    let c = jobs::cancel(&e.app, &sara, &queued.job_id.0).await.unwrap();
    assert_eq!(c.status, JobStatus::Cancelled);
    assert_eq!(jobs::run_pending(&e.app).await.unwrap(), 0, "cancelled jobs are skipped");
    assert!(jobs::cancel(&e.app, &sara, &forbidden.job_id.0).await.is_err(), "finished jobs cannot be cancelled");
}

#[tokio::test]
async fn stuck_jobs_are_reported_as_timed_out_never_succeeded() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let accepted = jobs::enqueue_export(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap();
    let conn = e.app.db.conn().await.unwrap();
    conn.execute("UPDATE jobs SET status = 'running', started_at = ?1 WHERE id = ?2", params!["2020-01-01T00:00:00Z", accepted.job_id.0.as_str()])
        .await
        .unwrap();
    jobs::tick(&e.app).await.unwrap();
    let v = jobs::get(&e.app, &a, &accepted.job_id.0).await.unwrap();
    assert_eq!(v.status, JobStatus::TimedOut);
    assert!(v.error.is_some() && v.result_url.is_none());
}

#[tokio::test]
async fn outbox_events_are_written_with_the_data_and_consumed_once() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [true; 5]).await;
    add_day(&e, &a, date(2026, 11, 2), [true; 5]).await;
    let conn = e.app.db.conn().await.unwrap();
    let before = backend::repositories::outbox::backlog(&conn).await.unwrap();
    assert!(before >= 2);
    assert_eq!(outbox::process_pending(&e.app, 500).await.unwrap() as i64, before);
    assert_eq!(backend::repositories::outbox::backlog(&conn).await.unwrap(), 0);
    assert_eq!(outbox::process_pending(&e.app, 500).await.unwrap(), 0);
    // a rolled-back write leaves no event behind
    let dup = records::create_prayer(&e.app, &a, day(date(2026, 11, 1), [true; 5]), None).await;
    assert!(dup.is_err());
    assert_eq!(backend::repositories::outbox::backlog(&conn).await.unwrap(), 0);
}

#[tokio::test]
async fn tick_makes_one_daily_backup_and_cleans_up() {
    let e = env().await;
    admin(&e, "sara").await;
    jobs::tick(&e.app).await.unwrap();
    jobs::tick(&e.app).await.unwrap();
    let list = backup::list(&e.app).unwrap();
    assert_eq!(list.len(), 1, "one automatic backup per day");
    assert!(list[0].name.starts_with("auto-"));
    e.app.clock.advance(25 * 3600);
    jobs::tick(&e.app).await.unwrap();
    assert_eq!(backup::list(&e.app).unwrap().len(), 2);
}

#[tokio::test]
async fn jobs_and_metrics_agree_with_the_grid() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    for d in 1..=4 {
        add_day(&e, &a, date(2026, 11, d), [d % 2 == 0, true, true, true, true]).await;
    }
    let grid = query::execute(&e.app, &a, "prayers", &QueryRequest { totals: true, ..QueryRequest::default() }).await.unwrap();
    let m = backend::services::metrics::compute(&e.app, &a, "prayers", &MetricsRequest { metrics: vec![metric::OVERVIEW.into()], filter: None }).await.unwrap();
    assert_eq!(grid.totals.unwrap()["completed"], m.values["overview"]["total_logged"], "dashboard and grid never disagree");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_worker_process_loop_runs_jobs_and_stops_on_shutdown() {
    use std::time::Duration;
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [true; 5]).await;
    let (tx, rx) = tokio::sync::watch::channel(false);
    let intervals = worker::Intervals { poll: Duration::from_millis(30), tick: Duration::from_millis(100), max_backoff: Duration::from_millis(200) };
    let handle = tokio::spawn(worker::run_until(e.app.clone(), rx, intervals));
    let accepted = jobs::enqueue_export(&e.app, &a, "prayers", &QueryRequest::default()).await.unwrap();
    let mut status = JobStatus::Queued;
    for _ in 0..100 {
        status = jobs::get(&e.app, &a, &accepted.job_id.0).await.unwrap().status;
        if status.is_final() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    assert_eq!(status, JobStatus::Succeeded, "the worker picked the job up by itself");
    assert_eq!(backup::list(&e.app).unwrap().len(), 1, "and made the daily backup");
    tx.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(2), handle).await.expect("worker stops after the shutdown signal").unwrap();
}
