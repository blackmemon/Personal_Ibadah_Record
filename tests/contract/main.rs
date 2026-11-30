//! The wire shapes of the shared contracts (docs/api_spec.md).

use serde_json::json;
use shared::errors::{FieldError, Problem};
use shared::jobs::{JobStatus, JobView};
use shared::modules::prayers::PrayerInput;
use shared::modules::users::{Role, UserView};
use shared::query::*;

#[test]
fn problem_json_has_the_documented_keys() {
    let p = Problem {
        kind: "https://errors.example/validation".into(),
        title: "Some fields need attention".into(),
        status: 422,
        code: "validation_failed".into(),
        request_id: "r-1".into(),
        errors: vec![FieldError { field: "date".into(), code: "invalid".into(), message: "Enter a valid date".into() }],
    };
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["type"], "https://errors.example/validation");
    for k in ["title", "status", "code", "request_id", "errors"] {
        assert!(v.get(k).is_some(), "{k}");
    }
    assert_eq!(serde_json::from_value::<Problem>(v).unwrap(), p);
    assert_eq!(p.message(), "Enter a valid date");
}

#[test]
fn query_request_wire_format() {
    let r: QueryRequest = serde_json::from_value(json!({
        "search": {"text": "x", "mode": "substring"},
        "filter": {"type": "group", "logic": "or", "children": [
            {"type": "rule", "field": "fajr", "op": "EQUALS", "value": true},
            {"type": "rule", "field": "date", "op": "DATE_RANGE", "value": ["2026-01-01", "2026-12-31"]}
        ]},
        "sort": [{"field": "date", "descending": true}],
        "page": {"mode": "cursor", "after": null, "size": 50},
        "totals": true
    }))
    .unwrap();
    assert_eq!(r.filter.as_ref().unwrap().depth(), 1);
    assert_eq!(r.page, PageRequest::Cursor { after: None, size: 50 });
    assert!(serde_json::from_value::<QueryRequest>(json!({"filter": {"type": "rule", "field": "a", "op": "NOPE"}})).is_err());
    assert!(serde_json::from_value::<QueryRequest>(json!({"sql": "select 1"})).is_err());
}

#[test]
fn json_names_follow_the_api_rules() {
    let u = UserView {
        id: 1,
        username: "a".into(),
        role: Role::Admin,
        active: true,
        mfa_enabled: false,
        created_at: "t".into(),
        last_login_at: None,
        row_version: 3,
    };
    let v = serde_json::to_value(&u).unwrap();
    assert_eq!(v["role"], "admin");
    assert!(v.as_object().unwrap().keys().all(|k| k.chars().all(|c| c.is_ascii_lowercase() || c == '_')), "snake_case fields");
    let j = JobView {
        job_id: shared::ids::JobId("j".into()),
        kind: "export".into(),
        status: JobStatus::TimedOut,
        progress: None,
        error: None,
        result_url: None,
        created_at: "t".into(),
    };
    assert_eq!(serde_json::to_value(&j).unwrap()["status"], "timed_out");
    assert!(
        serde_json::from_value::<PrayerInput>(
            json!({"date": "2026-01-01", "fajr": true, "dhuhr": true, "asr": true, "maghrib": true, "isha": true, "user_id": 9})
        )
        .is_err(),
        "unknown fields are rejected"
    );
}
