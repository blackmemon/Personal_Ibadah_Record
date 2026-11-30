//! Use cases end to end on a real database: records, change log, imports, metrics, settings, users.

#[path = "../support/mod.rs"]
mod support;

use backend::modules::{CHANGE_LOG, PRAYERS};
use backend::services::{imports, metrics, query, records, users};
use backend::ServiceError;
use serde_json::json;
use shared::modules::imports::{ImportMode, PreviewStatus};
use shared::modules::prayers::PrayerInput;
use shared::modules::sadaqah::SadaqahInput;
use shared::modules::settings::Settings;
use shared::modules::users::{Role, UserPatch};
use shared::query::*;
use support::*;

fn req() -> QueryRequest {
    QueryRequest::default()
}

#[tokio::test]
async fn create_update_delete_with_row_version() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let r = add_day(&e, &a, date(2026, 11, 1), [true, false, false, false, false]).await;
    assert_eq!((r.row_version, r.count()), (1, 1));
    let mut input = PrayerInput::from(&r);
    input.dhuhr = true;
    let updated = records::update_prayer(&e.app, &a, r.id, Some(1), input.clone()).await.unwrap();
    assert_eq!((updated.row_version, updated.count()), (2, 2));
    assert!(matches!(records::update_prayer(&e.app, &a, r.id, Some(1), input.clone()).await, Err(ServiceError::StaleVersion { current: 2 })));
    assert!(matches!(records::update_prayer(&e.app, &a, r.id, None, input).await, Err(ServiceError::PreconditionRequired)));
    assert!(matches!(records::delete_prayer(&e.app, &a, r.id, Some(1)).await, Err(ServiceError::StaleVersion { .. })));
    records::delete_prayer(&e.app, &a, r.id, Some(2)).await.unwrap();
    assert!(matches!(records::get_prayer(&e.app, &a, r.id).await, Err(ServiceError::NotFound)));
}

#[tokio::test]
async fn validation_and_duplicates() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [true; 5]).await;
    let dup = records::create_prayer(&e.app, &a, day(date(2026, 11, 1), [false; 5]), None).await;
    assert!(matches!(dup, Err(ServiceError::Conflict { code: "duplicate", .. })));
    let future = records::create_prayer(&e.app, &a, day(date(2030, 1, 1), [false; 5]), None).await;
    assert!(matches!(future, Err(ServiceError::Validation(_))), "future days need the planning setting");
    let mut long = day(date(2026, 11, 2), [false; 5]);
    long.notes = Some("x".repeat(5_000));
    assert!(matches!(records::create_prayer(&e.app, &a, long, None).await, Err(ServiceError::Validation(_))));
    let bad_sad = SadaqahInput { month: date(2026, 11, 1), salary: -5, sadaqah_rate: Some(3.0), planned_sadaqah: 0, payment_date: None, notes: None };
    assert!(matches!(records::create_sadaqah(&e.app, &a, bad_sad, None).await, Err(ServiceError::Validation(_))));
}

#[tokio::test]
async fn future_planning_setting_unlocks_future_days_and_is_logged() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let mut s = records::get_settings(&e.app, &a).await.unwrap();
    assert!(!s.future_planning_enabled);
    s.future_planning_enabled = true;
    s.currency_symbol = " PKR ".into();
    let saved = records::put_settings(&e.app, &a, s.clone()).await.unwrap();
    assert_eq!(saved.currency_symbol, "PKR");
    assert!(records::create_prayer(&e.app, &a, day(date(2030, 1, 1), [false; 5]), None).await.is_ok());
    s.currency_symbol = "".into();
    assert!(matches!(records::put_settings(&e.app, &a, s).await, Err(ServiceError::Validation(_))));
    let log = query::execute(
        &e.app,
        &a,
        CHANGE_LOG,
        &QueryRequest { filter: Some(FilterNode::rule("record_type", Operator::Equals, Value::Text("settings".into()))), ..req() },
    )
    .await
    .unwrap();
    assert_eq!(log.total, Some(2), "two changed settings, two change-log lines");
}

#[tokio::test]
async fn change_log_records_field_changes_and_masks_private_text() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    let r = add_day(&e, &a, date(2026, 11, 1), [false; 5]).await;
    let mut input = PrayerInput::from(&r);
    input.fajr = true;
    input.notes = Some("very private note".into());
    records::update_prayer(&e.app, &a, r.id, Some(1), input).await.unwrap();
    let log = query::execute(
        &e.app,
        &a,
        CHANGE_LOG,
        &QueryRequest {
            filter: Some(FilterNode::and(vec![
                FilterNode::rule("record_id", Operator::Equals, Value::Int(r.id)),
                FilterNode::rule("action", Operator::Equals, Value::Text("update".into())),
            ])),
            sort: vec![SortKey { field: "field".into(), descending: false }],
            ..req()
        },
    )
    .await
    .unwrap();
    let rows: Vec<_> = log.rows.iter().map(|r| (r["field"].as_str().unwrap().to_string(), r["old_value"].clone(), r["new_value"].clone())).collect();
    assert_eq!(rows, vec![("fajr".to_string(), json!("no"), json!("yes")), ("notes".to_string(), json!(null), json!("(text)"))]);
    assert!(!serde_json::to_string(&log.rows).unwrap().contains("very private"));
}

#[tokio::test]
async fn import_preview_commit_replace_and_all_or_nothing() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2026, 11, 1), [false; 5]).await;
    let header = imports::template(&imports::Kind::Prayers);
    let good = format!("{header}2026-11-01,yes,yes,yes,yes,yes,from file\n2026-11-02,yes,no,no,no,no,\n");
    let p = imports::preview(&e.app, &a, &imports::Kind::Prayers, ImportMode::Insert, good.as_bytes()).await.unwrap();
    assert_eq!((p.new_rows, p.error_rows, p.can_commit), (1, 1, false), "the existing date is an error in insert mode");
    assert!(p.rows.iter().any(|r| r.status == PreviewStatus::Error));
    let err = imports::commit(&e.app, &a, &imports::Kind::Prayers, ImportMode::Insert, good.as_bytes()).await;
    assert!(matches!(err, Err(ServiceError::Validation(_))));
    let still = query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap();
    assert_eq!(still.total, Some(1), "nothing was saved");
    let done = imports::commit(&e.app, &a, &imports::Kind::Prayers, ImportMode::Replace, good.as_bytes()).await.unwrap();
    assert_eq!((done.inserted, done.replaced), (1, 1));
    let all = query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap();
    assert_eq!(all.total, Some(2));
    let again = imports::commit(&e.app, &a, &imports::Kind::Prayers, ImportMode::Insert, good.as_bytes()).await;
    assert!(again.is_err(), "a second identical upload creates no duplicates");
    let bad_header = "date,fajr\n2026-11-03,yes\n";
    let p = imports::preview(&e.app, &a, &imports::Kind::Prayers, ImportMode::Insert, bad_header.as_bytes()).await.unwrap();
    assert!(p.file_error.is_some() && !p.can_commit);
}

#[tokio::test]
async fn metrics_follow_the_filter() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    add_day(&e, &a, date(2025, 12, 31), [true; 5]).await;
    add_day(&e, &a, date(2026, 1, 1), [true, true, false, false, false]).await;
    add_day(&e, &a, date(2026, 1, 3), [false; 5]).await;
    let m = |filter| {
        let (e, a) = (&e, &a);
        async move {
            let req = MetricsRequest {
                metrics: vec!["overview".into(), "years".into(), "yearly_trend".into(), "missing_dates".into(), "summary_date".into()],
                filter,
            };
            metrics::compute(&e.app, a, PRAYERS, &req).await
        }
    };
    let all = m(None).await.unwrap();
    assert_eq!(all.values["overview"]["tracked_days"], json!(3));
    assert_eq!(all.values["years"], json!([2025, 2026]));
    assert_eq!(all.values["missing_dates"], json!(["2026-01-02"]));
    assert_eq!(all.values["summary_date"], json!("2026-01-01"));
    let y2026 = m(Some(FilterNode::rule(
        "date",
        Operator::DateRange,
        Value::Range(Box::new(Value::Text("2026-01-01".into())), Box::new(Value::Text("2026-12-31".into()))),
    )))
    .await
    .unwrap();
    assert_eq!(y2026.values["overview"]["tracked_days"], json!(2));
    assert_eq!(y2026.values["overview"]["total_logged"], json!(2));
    assert!(metrics::compute(&e.app, &a, PRAYERS, &MetricsRequest { metrics: vec!["nope".into()], filter: None }).await.is_err());
    assert!(metrics::compute(&e.app, &a, PRAYERS, &MetricsRequest { metrics: vec![], filter: None }).await.is_err());
}

#[tokio::test]
async fn sadaqah_summary_metric() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    for (m, salary, rate) in [(9, 100_000, 0.02), (10, 120_000, 0.03)] {
        records::create_sadaqah(
            &e.app,
            &a,
            SadaqahInput {
                month: date(2026, m, 1),
                salary,
                sadaqah_rate: Some(rate),
                planned_sadaqah: (salary as f64 * rate) as i64,
                payment_date: None,
                notes: None,
            },
            None,
        )
        .await
        .unwrap();
    }
    let r = metrics::compute(&e.app, &a, "sadaqah", &MetricsRequest { metrics: vec!["sadaqah_summary".into()], filter: None }).await.unwrap();
    let s: shared::modules::dashboard::SadaqahSummary = r.get("sadaqah_summary").unwrap();
    assert_eq!((s.months, s.planned_so_far, s.annual_sadaqah), (2, 5_600, 33_000));
}

#[tokio::test]
async fn people_management_rules() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let me = users::get(&e.app, &adm, adm.user_id.0).await.unwrap();
    let last = users::patch(&e.app, &adm, me.id, Some(me.row_version), UserPatch { role: Some(Role::Member), ..Default::default() }).await;
    assert!(matches!(last, Err(ServiceError::Conflict { .. })), "the last administrator cannot be demoted");
    let off = users::patch(&e.app, &adm, me.id, Some(me.row_version), UserPatch { active: Some(false), ..Default::default() }).await;
    assert!(matches!(off, Err(ServiceError::Conflict { .. })));
    let s = users::get(&e.app, &adm, sara.user_id.0).await.unwrap();
    let promoted = users::patch(&e.app, &adm, s.id, Some(s.row_version), UserPatch { role: Some(Role::Admin), ..Default::default() }).await.unwrap();
    assert_eq!((promoted.role, promoted.row_version), (Role::Admin, s.row_version + 1));
    assert!(matches!(users::patch(&e.app, &adm, s.id, Some(s.row_version), UserPatch::default()).await, Err(ServiceError::StaleVersion { .. })));
    // now the original admin may step down
    users::patch(&e.app, &adm, me.id, Some(me.row_version), UserPatch { role: Some(Role::Member), ..Default::default() }).await.unwrap();
    let sara = backend::services::account::actor_for_user(&e.app, sara.user_id.0, "t").await.unwrap();
    assert_eq!(sara.role, Role::Admin, "actors are rebuilt from the stored role on every request");
    let dup = users::create(&e.app, &sara, shared::modules::users::NewUser { username: "SARA".into(), password: PASSWORD.into(), role: Role::Member }).await;
    assert!(matches!(dup, Err(ServiceError::Conflict { code: "duplicate", .. })), "names are unique ignoring case");
    let cards = users::roles(&e.app, &sara).await.unwrap();
    assert_eq!(cards.iter().map(|c| c.user_count).sum::<u32>(), 2);
    assert!(cards.iter().find(|c| c.role == Role::Admin).unwrap().permissions.contains(&"users.manage".to_string()));
}

#[tokio::test]
async fn erasing_a_person_removes_their_data_and_blocks_sign_in() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    add_day(&e, &sara, date(2026, 11, 1), [true; 5]).await;
    records::put_settings(&e.app, &sara, Settings { currency_symbol: "PKR".into(), ..Settings::default() }).await.unwrap();
    assert!(users::erase(&e.app, &adm, sara.user_id.0, false).await.is_err(), "needs confirmation");
    assert!(users::erase(&e.app, &adm, adm.user_id.0, true).await.is_err(), "not yourself");
    users::erase(&e.app, &adm, sara.user_id.0, true).await.unwrap();
    assert_eq!(query::execute(&e.app, &sara, PRAYERS, &req()).await.unwrap().total, Some(0));
    let gone = users::get(&e.app, &adm, sara.user_id.0).await.unwrap();
    assert!(gone.username.starts_with("erased-") && !gone.active);
    let login = backend::services::account::login(&e.app, shared::auth::LoginRequest { username: "sara".into(), password: PASSWORD.into() }, None, None).await;
    assert!(login.is_err());
}

#[tokio::test]
async fn clearing_own_data_touches_only_own_data() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let omar = member(&e, &adm, "omar").await;
    add_day(&e, &sara, date(2026, 11, 1), [true; 5]).await;
    add_day(&e, &omar, date(2026, 11, 1), [true; 5]).await;
    records::clear_own_data(&e.app, &sara).await.unwrap();
    assert_eq!(query::execute(&e.app, &sara, PRAYERS, &req()).await.unwrap().total, Some(0));
    assert_eq!(query::execute(&e.app, &omar, PRAYERS, &req()).await.unwrap().total, Some(1));
}
