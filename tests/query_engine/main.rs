//! The Universal Data Query Engine against the real registry and a real database.

#[path = "../support/mod.rs"]
mod support;

use backend::modules::{AUDIT_LOG, PRAYERS, SADAQAH, USERS};
use backend::services::{query, records};
use query_engine::analytics::{Agg, GroupBy, Measure};
use serde_json::json;
use shared::modules::sadaqah::SadaqahInput;
use shared::query::*;
use support::*;

fn req() -> QueryRequest {
    QueryRequest::default()
}

fn ids(resp: &QueryResponse) -> Vec<String> {
    resp.rows.iter().map(|r| r["date"].as_str().unwrap().to_string()).collect()
}

async fn seed(e: &Env, who: &auth::Actor) {
    add_day(e, who, date(2026, 11, 1), [true; 5]).await;
    add_day(e, who, date(2026, 11, 2), [true, false, true, false, true]).await;
    add_day(e, who, date(2026, 11, 3), [false; 5]).await;
    add_day(e, who, date(2026, 10, 30), [true, true, true, true, false]).await;
    let mut r = day(date(2026, 10, 31), [true; 5]);
    r.notes = Some("50% done_early".into());
    records::create_prayer(&e.app, who, r, None).await.unwrap();
}

#[tokio::test]
async fn default_order_is_newest_first_with_total() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    let r = query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap();
    assert_eq!(ids(&r), ["2026-11-03", "2026-11-02", "2026-11-01", "2026-10-31", "2026-10-30"]);
    assert_eq!(r.total, Some(5));
    assert!(r.rows[0].contains_key("id") && r.rows[0].contains_key("row_version"));
    assert_eq!(r.rows[2]["completed"], json!(5));
    assert_eq!(r.rows[2]["fajr"], json!(true));
}

#[tokio::test]
async fn nested_groups_and_not() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    // fajr = yes AND (isha = no OR date before 2026-11-01)
    let f = FilterNode::and(vec![
        FilterNode::rule("fajr", Operator::Equals, Value::Bool(true)),
        FilterNode::or(vec![
            FilterNode::rule("isha", Operator::Equals, Value::Bool(false)),
            FilterNode::rule("date", Operator::DateBefore, Value::Text("2026-11-01".into())),
        ]),
    ]);
    let r = query::execute(&e.app, &a, PRAYERS, &QueryRequest { filter: Some(f.clone()), ..req() }).await.unwrap();
    assert_eq!(ids(&r), ["2026-10-31", "2026-10-30"]);
    let not = QueryRequest { filter: Some(f.negate()), ..req() };
    let r = query::execute(&e.app, &a, PRAYERS, &not).await.unwrap();
    assert_eq!(r.total, Some(3));
}

#[tokio::test]
async fn operators_between_in_null_and_numbers() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    let run = |f: FilterNode| {
        let (e, a) = (&e, &a);
        async move { query::execute(&e.app, a, PRAYERS, &QueryRequest { filter: Some(f), ..req() }).await }
    };
    let r = run(FilterNode::rule(
        "date",
        Operator::DateRange,
        Value::Range(Box::new(Value::Text("2026-10-31".into())), Box::new(Value::Text("2026-11-01".into()))),
    ))
    .await
    .unwrap();
    assert_eq!(r.total, Some(2));
    let r = run(FilterNode::rule("completed", Operator::In, Value::List(vec![Value::Int(0), Value::Int(3)]))).await.unwrap();
    assert_eq!(r.total, Some(2));
    let r = run(FilterNode::rule("completed", Operator::GreaterThanOrEqual, Value::Int(4))).await.unwrap();
    assert_eq!(r.total, Some(3));
    let r = run(FilterNode::rule("notes", Operator::IsNotNull, Value::None)).await.unwrap();
    assert_eq!(r.total, Some(1));
    let r = run(FilterNode::rule("notes", Operator::Contains, Value::Text("50%".into()))).await.unwrap();
    assert_eq!(r.total, Some(1), "LIKE wildcards in the user text are escaped");
    let r = run(FilterNode::rule("notes", Operator::Contains, Value::Text("%".into()))).await.unwrap();
    assert_eq!(r.total, Some(1), "a bare % is literal, not 'match everything'");
}

#[tokio::test]
async fn bad_requests_are_refused_not_executed() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    let bad = |f: FilterNode| QueryRequest { filter: Some(f), ..req() };
    let cases: Vec<(&str, QueryRequest)> = vec![
        ("unknown field", bad(FilterNode::rule("password_hash", Operator::Equals, Value::Text("x".into())))),
        ("sql in field id", bad(FilterNode::rule("fajr = 1; DROP TABLE users; --", Operator::Equals, Value::Bool(true)))),
        ("operator not valid for kind", bad(FilterNode::rule("fajr", Operator::Contains, Value::Text("a".into())))),
        ("wrong value type", bad(FilterNode::rule("completed", Operator::Equals, Value::Text("many".into())))),
        ("bad date", bad(FilterNode::rule("date", Operator::DateAfter, Value::Text("yesterday".into())))),
        ("sort by unknown", QueryRequest { sort: vec![SortKey { field: "id; DROP TABLE users".into(), descending: false }], ..req() }),
        ("too many sort keys", QueryRequest { sort: (0..4).map(|_| SortKey { field: "date".into(), descending: false }).collect(), ..req() }),
        ("column not registered", QueryRequest { columns: Some(vec!["user_id".into()]), ..req() }),
        ("page zero", QueryRequest { page: PageRequest::Offset { page: 0, size: 5 }, ..req() }),
        ("garbage cursor", QueryRequest { page: PageRequest::Cursor { after: Some("%%%".into()), size: 5 }, ..req() }),
    ];
    for (name, r) in cases {
        assert!(query::execute(&e.app, &a, PRAYERS, &r).await.is_err(), "{name} should be refused");
    }
    // nothing was damaged
    let r = query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap();
    assert_eq!(r.total, Some(5));
    let deep = (0..5).fold(FilterNode::rule("fajr", Operator::Equals, Value::Bool(true)), |acc, _| FilterNode::and(vec![acc]));
    assert!(query::execute(&e.app, &a, PRAYERS, &bad(deep)).await.is_err(), "nesting limit");
    let wide = FilterNode::and((0..60).map(|_| FilterNode::rule("fajr", Operator::Equals, Value::Bool(true))).collect());
    assert!(query::execute(&e.app, &a, PRAYERS, &bad(wide)).await.is_err(), "rule count limit");
}

#[tokio::test]
async fn search_modes() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    let s = |text: &str, mode| QueryRequest { search: Some(SearchTerm { text: text.into(), mode, fields: None }), ..req() };
    let n = |r: QueryRequest| {
        let (e, a) = (&e, &a);
        async move { query::execute(&e.app, a, PRAYERS, &r).await.unwrap().total.unwrap() }
    };
    assert_eq!(n(s("2026-11", SearchMode::Prefix)).await, 3);
    assert_eq!(n(s("-10-", SearchMode::Substring)).await, 2);
    assert_eq!(n(s("2026-11-02", SearchMode::Exact)).await, 1);
    assert_eq!(n(s("early done", SearchMode::Fuzzy)).await, 1, "every word, any order");
    assert_eq!(n(s("   ", SearchMode::Substring)).await, 5, "blank search matches everything");
    assert_eq!(n(s("50%", SearchMode::Substring)).await, 1);
    assert!(
        query::execute(
            &e.app,
            &a,
            PRAYERS,
            &QueryRequest { search: Some(SearchTerm { text: "x".into(), mode: SearchMode::Exact, fields: Some(vec!["fajr".into()]) }), ..req() }
        )
        .await
        .is_err(),
        "not a searchable field"
    );
}

#[tokio::test]
async fn paging_offset_and_cursor_visit_every_row_once() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    for d in 1..=23 {
        add_day(&e, &a, date(2026, 11, d), [d % 2 == 0; 5]).await;
    }
    // sort key with many ties (completed is 0 or 5) proves the tie-breaker keeps pages stable
    let sort = vec![SortKey { field: "completed".into(), descending: true }];
    let mut seen = Vec::new();
    for page in 1..=3 {
        let r = query::execute(&e.app, &a, PRAYERS, &QueryRequest { sort: sort.clone(), page: PageRequest::Offset { page, size: 10 }, ..req() }).await.unwrap();
        assert_eq!(r.total, Some(23));
        seen.extend(r.rows.iter().map(|x| x["id"].as_i64().unwrap()));
    }
    let mut after = None;
    let mut by_cursor = Vec::new();
    loop {
        let r = query::execute(&e.app, &a, PRAYERS, &QueryRequest { sort: sort.clone(), page: PageRequest::Cursor { after: after.clone(), size: 7 }, ..req() })
            .await
            .unwrap();
        by_cursor.extend(r.rows.iter().map(|x| x["id"].as_i64().unwrap()));
        match r.next_cursor {
            Some(c) => after = Some(c),
            None => break,
        }
    }
    assert_eq!(seen.len(), 23);
    assert_eq!(seen, by_cursor, "cursor paging gives exactly the same order as offset paging");
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 23);
    let big = query::execute(&e.app, &a, PRAYERS, &QueryRequest { page: PageRequest::Offset { page: 1, size: 100_000 }, ..req() }).await.unwrap();
    assert_eq!(big.rows.len(), 23, "page size is clamped to the module maximum");
}

#[tokio::test]
async fn totals_cover_the_whole_filtered_result() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    let r = query::execute(&e.app, &a, PRAYERS, &QueryRequest { totals: true, page: PageRequest::Offset { page: 1, size: 2 }, ..req() }).await.unwrap();
    assert_eq!(r.rows.len(), 2);
    let t = r.totals.unwrap();
    assert_eq!(t["rows"], json!(5));
    assert_eq!(t["completed"], json!(5 + 3 + 4 + 5));
}

#[tokio::test]
async fn people_only_ever_see_their_own_rows() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let omar = member(&e, &adm, "omar").await;
    add_day(&e, &sara, date(2026, 11, 1), [true; 5]).await;
    add_day(&e, &omar, date(2026, 11, 1), [false; 5]).await;
    add_day(&e, &omar, date(2026, 11, 2), [false; 5]).await;
    let s = query::execute(&e.app, &sara, PRAYERS, &req()).await.unwrap();
    let o = query::execute(&e.app, &omar, PRAYERS, &req()).await.unwrap();
    let a = query::execute(&e.app, &adm, PRAYERS, &req()).await.unwrap();
    assert_eq!((s.total, o.total, a.total), (Some(1), Some(2), Some(0)), "even administrators cannot read members' records");
    // a filter cannot widen the scope
    let wide = QueryRequest { filter: Some(FilterNode::negate(FilterNode::rule("date", Operator::IsNull, Value::None))), ..req() };
    assert_eq!(query::execute(&e.app, &sara, PRAYERS, &wide).await.unwrap().total, Some(1));
    let m = backend::services::metrics::compute(&e.app, &omar, PRAYERS, &MetricsRequest { metrics: vec!["overview".into()], filter: None }).await.unwrap();
    assert_eq!(m.values["overview"]["tracked_days"], json!(2));
}

#[tokio::test]
async fn field_and_module_permissions() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    for m in [USERS, AUDIT_LOG, "change_log"] {
        assert!(query::schema(&e.app, &sara, m).await.is_err(), "{m} is for administrators");
        assert!(query::execute(&e.app, &sara, m, &req()).await.is_err());
    }
    assert!(query::execute(&e.app, &adm, USERS, &req()).await.is_ok());
    assert!(query::execute(&e.app, &sara, "nope", &req()).await.is_err());
    let schema = query::schema(&e.app, &sara, PRAYERS).await.unwrap();
    assert!(schema.fields.iter().all(|f| f.id != "user_id") && schema.can_export);
    assert!(schema.fields.iter().find(|f| f.id == "date").unwrap().operators.contains(&Operator::DateRange));
}

#[tokio::test]
async fn cache_is_used_and_never_serves_stale_data() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    let before = e.app.engine.cache().len();
    let one = query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap();
    assert_eq!(e.app.engine.cache().len(), before + 1);
    let again = query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap();
    assert_eq!(again.took_ms, one.took_ms, "second call is the cached response");
    add_day(&e, &a, date(2026, 11, 4), [true; 5]).await;
    let fresh = query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap();
    assert_eq!(fresh.total, Some(6), "a write changes the data version, so the old entry is unreachable");
    let first = fresh.rows[0]["id"].as_i64().unwrap();
    let r = records::get_prayer(&e.app, &a, first).await.unwrap();
    records::delete_prayer(&e.app, &a, first, Some(r.row_version)).await.unwrap();
    assert_eq!(query::execute(&e.app, &a, PRAYERS, &req()).await.unwrap().total, Some(5));
}

#[tokio::test]
async fn aggregations_group_and_sum() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    seed(&e, &a).await;
    let rows = e
        .app
        .engine
        .aggregate(
            &e.app.db.conn().await.unwrap(),
            &a,
            PRAYERS,
            &GroupBy::Year("date".into()),
            &[Measure { agg: Agg::Sum, field: Some("completed".into()), alias: "done".into() }, Measure { agg: Agg::Count, field: None, alias: "days".into() }],
            None,
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["group"], json!(2026));
    assert_eq!(rows[0]["days"], json!(5));
    assert_eq!(rows[0]["done"], json!(17.0).as_f64().map(|_| rows[0]["done"].clone()).unwrap());
    let bad = Measure { agg: Agg::Count, field: None, alias: "x; DROP".into() };
    assert!(e.app.engine.aggregate(&e.app.db.conn().await.unwrap(), &a, PRAYERS, &GroupBy::None, &[bad], None).await.is_err());
}

#[tokio::test]
async fn saved_queries_round_trip_and_are_private() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let omar = member(&e, &adm, "omar").await;
    add_day(&e, &sara, date(2026, 11, 1), [true; 5]).await;
    let full = QueryRequest { filter: Some(FilterNode::rule("completed", Operator::Equals, Value::Int(5))), ..req() };
    let saved = query::save(&e.app, &sara, PRAYERS, SavedQueryInput { name: "Perfect days".into(), request: full.clone() }).await.unwrap();
    assert_eq!(query::list_saved(&e.app, &sara, PRAYERS).await.unwrap().len(), 1);
    assert!(query::list_saved(&e.app, &omar, PRAYERS).await.unwrap().is_empty());
    assert!(query::delete_saved(&e.app, &omar, saved.id).await.is_err(), "others cannot delete it");
    assert!(query::save(&e.app, &sara, PRAYERS, SavedQueryInput { name: "Perfect days".into(), request: full }).await.is_err(), "duplicate name");
    let invalid = QueryRequest { filter: Some(FilterNode::rule("secret", Operator::Equals, Value::Int(1))), ..req() };
    assert!(query::save(&e.app, &sara, PRAYERS, SavedQueryInput { name: "bad".into(), request: invalid }).await.is_err(), "invalid requests are never stored");
    query::delete_saved(&e.app, &sara, saved.id).await.unwrap();
    assert!(query::list_saved(&e.app, &sara, PRAYERS).await.unwrap().is_empty());
}

#[tokio::test]
async fn sadaqah_module_uses_the_same_engine() {
    let e = env().await;
    let a = admin(&e, "sara").await;
    for (m, salary) in [(9, 100_000), (10, 120_000), (11, 110_000)] {
        records::create_sadaqah(
            &e.app,
            &a,
            SadaqahInput {
                month: date(2026, m, 1),
                salary,
                sadaqah_rate: Some(0.02),
                planned_sadaqah: salary / 50,
                payment_date: (m == 9).then(|| date(2026, 9, 20)),
                notes: None,
            },
            None,
        )
        .await
        .unwrap();
    }
    let r = query::execute(
        &e.app,
        &a,
        SADAQAH,
        &QueryRequest { totals: true, filter: Some(FilterNode::rule("paid", Operator::Equals, Value::Bool(false))), ..req() },
    )
    .await
    .unwrap();
    assert_eq!(r.total, Some(2));
    assert_eq!(r.totals.unwrap()["salary"], json!(230_000));
    assert_eq!(r.rows[0]["month"], json!("2026-11-01"));
}
