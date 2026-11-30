//! Deny by default: hidden controls are also refused by the server; nobody reaches another person's data.

#[path = "../support/mod.rs"]
mod support;

use backend::modules::PRAYERS;
use backend::services::{backup, imports, query, records, users};
use backend::ServiceError;
use shared::modules::imports::ImportMode;
use shared::modules::prayers::PrayerInput;
use shared::modules::users::{NewUser, Role, UserPatch};
use shared::query::*;
use support::*;

#[tokio::test]
async fn members_are_refused_every_admin_use_case() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    assert!(matches!(
        users::create(&e.app, &sara, NewUser { username: "x".into(), password: PASSWORD.into(), role: Role::Admin }).await,
        Err(ServiceError::Forbidden)
    ));
    assert!(matches!(users::get(&e.app, &sara, adm.user_id.0).await, Err(ServiceError::Forbidden)));
    assert!(
        matches!(
            users::patch(&e.app, &sara, sara.user_id.0, Some(1), UserPatch { role: Some(Role::Admin), ..Default::default() }).await,
            Err(ServiceError::Forbidden)
        ),
        "no self-promotion"
    );
    assert!(matches!(users::erase(&e.app, &sara, adm.user_id.0, true).await, Err(ServiceError::Forbidden)));
    assert!(matches!(users::roles(&e.app, &sara).await, Err(ServiceError::Forbidden)));
    assert!(matches!(backup::admin_list(&e.app, &sara).await, Err(ServiceError::Forbidden)));
    assert!(matches!(backup::admin_create(&e.app, &sara).await, Err(ServiceError::Forbidden)));
    assert!(matches!(backup::admin_restore(&e.app, &sara, "backup-20260101-000000-v3-aaaaaa.db", true).await, Err(ServiceError::Forbidden)));
    assert!(backup::admin_path(&e.app, &sara, "x").await.is_err());
}

#[tokio::test]
async fn nobody_can_read_change_or_delete_another_persons_records() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let omar = member(&e, &adm, "omar").await;
    let theirs = add_day(&e, &sara, date(2026, 11, 1), [true; 5]).await;
    // another member, and even an administrator, gets "not found": existence is not revealed
    for who in [&omar, &adm] {
        assert!(matches!(records::get_prayer(&e.app, who, theirs.id).await, Err(ServiceError::NotFound)));
        assert!(matches!(records::update_prayer(&e.app, who, theirs.id, Some(1), PrayerInput::from(&theirs)).await, Err(ServiceError::NotFound)));
        assert!(matches!(records::delete_prayer(&e.app, who, theirs.id, Some(1)).await, Err(ServiceError::NotFound)));
    }
    let after = records::get_prayer(&e.app, &sara, theirs.id).await.unwrap();
    assert_eq!(after.row_version, 1, "nothing changed");
    // omar importing a file never touches sara's rows
    let csv = format!("{}2026-11-01,no,no,no,no,no,\n", imports::template(&imports::Kind::Prayers));
    imports::commit(&e.app, &omar, &imports::Kind::Prayers, ImportMode::Replace, csv.as_bytes()).await.unwrap();
    assert_eq!(records::get_prayer(&e.app, &sara, theirs.id).await.unwrap().count(), 5);
}

#[tokio::test]
async fn module_and_metric_permissions_are_checked_in_the_service() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    for m in ["users", "audit_log", "change_log"] {
        let r = query::execute(&e.app, &sara, m, &QueryRequest::default()).await;
        assert!(matches!(r, Err(ServiceError::Forbidden)), "{m}");
        assert!(matches!(backend::exports::request(&e.app, &sara, m, &QueryRequest::default()).await, Err(ServiceError::Forbidden)), "{m} export");
    }
    let metrics = backend::services::metrics::compute(&e.app, &sara, "users", &MetricsRequest { metrics: vec!["users_by_role".into()], filter: None }).await;
    assert!(matches!(metrics, Err(ServiceError::Forbidden)));
    // an administrator reads people and the audit log, but never members' records
    assert!(query::execute(&e.app, &adm, "users", &QueryRequest::default()).await.unwrap().total.unwrap() >= 2);
    assert!(query::execute(&e.app, &adm, "audit_log", &QueryRequest::default()).await.unwrap().total.unwrap() >= 1);
    add_day(&e, &sara, date(2026, 11, 1), [true; 5]).await;
    assert_eq!(query::execute(&e.app, &adm, PRAYERS, &QueryRequest::default()).await.unwrap().total, Some(0));
}

#[tokio::test]
async fn saved_queries_and_jobs_belong_to_one_person() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let omar = member(&e, &adm, "omar").await;
    let accepted = backend::jobs::enqueue_export(&e.app, &sara, PRAYERS, &QueryRequest::default()).await.unwrap();
    assert!(matches!(backend::jobs::get(&e.app, &omar, &accepted.job_id.0).await, Err(ServiceError::NotFound)));
    assert!(matches!(backend::jobs::cancel(&e.app, &omar, &accepted.job_id.0).await, Err(ServiceError::NotFound)));
    assert!(matches!(backend::jobs::result(&e.app, &omar, &accepted.job_id.0).await, Err(ServiceError::NotFound)));
    assert!(backend::jobs::get(&e.app, &sara, &accepted.job_id.0).await.is_ok());
}

#[tokio::test]
async fn no_request_contract_accepts_a_tenant_or_owner_id() {
    // static check over the shared contracts: ids of owners never travel in request types
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../shared/src");
    fn walk(p: &std::path::Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(p).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(std::fs::read_to_string(&path).unwrap());
            }
        }
    }
    let mut files = Vec::new();
    walk(&dir, &mut files);
    let all = files.join("\n").to_lowercase();
    for banned in ["tenant_id", "owner_id", "user_id:", "company_id"] {
        assert!(!all.contains(banned), "shared contracts must not contain {banned}");
    }
}
