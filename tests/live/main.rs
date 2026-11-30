//! The real gateway over real HTTP: sessions, CSRF, headers, problem+json, versions, static bundles.

#[path = "../support/mod.rs"]
mod support;

use std::collections::HashMap;
use std::sync::Mutex;

use backend::App;
use configs::Settings;
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use support::PASSWORD;

struct Live {
    base: String,
    server: Option<gateway::RunningServer>,
    app: std::sync::Arc<App>,
    dir: std::path::PathBuf,
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn start() -> Live {
    let dir = std::env::temp_dir().join(format!(
        "ibadah-live-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    let dist = dir.join("dist");
    for (p, c) in [
        ("public/index.html", "PUBLIC LOADER"),
        ("public/assets/app-1234.js", "console.log('public')"),
        ("protected/index.html", "PROTECTED LOADER"),
        ("protected/assets/secret-9876.wasm", "WASM BYTES"),
    ] {
        let f = dist.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, c).unwrap();
    }
    std::fs::write(dist.join("public/assets/app-1234.js.br"), b"BROTLI BYTES").unwrap();
    let mut settings = Settings::new(dir.join("data"), dist);
    settings.bind = "127.0.0.1:0".parse().unwrap();
    settings.embedded_worker = false;
    let app = App::open(settings).await.unwrap();
    let server = gateway::start(app.clone()).await.unwrap();
    Live { base: format!("http://{}", server.addr), server: Some(server), app, dir }
}

/// A browser-like client: keeps cookies, remembers the CSRF token.
struct Browser {
    http: reqwest::Client,
    base: String,
    cookies: Mutex<HashMap<String, String>>,
    csrf: Mutex<String>,
}

struct Reply {
    status: StatusCode,
    headers: reqwest::header::HeaderMap,
    body: bytes::Bytes,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
    fn header(&self, name: &str) -> String {
        self.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string()
    }
    fn code(&self) -> String {
        self.json()["code"].as_str().unwrap_or("").to_string()
    }
}

impl Browser {
    fn new(l: &Live) -> Browser {
        Browser {
            http: reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap(),
            base: l.base.clone(),
            cookies: Mutex::new(HashMap::new()),
            csrf: Mutex::new(String::new()),
        }
    }

    /// The current CSRF token (the lock is released before any await).
    fn token(&self) -> String {
        self.csrf.lock().unwrap().clone()
    }

    fn cookie_header(&self) -> String {
        self.cookies.lock().unwrap().iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
    }

    async fn send(&self, method: Method, path: &str, headers: &[(&str, String)], content_type: Option<&str>, body: Vec<u8>) -> Reply {
        let mut req = self.http.request(method, format!("{}{}", self.base, path));
        let cookie = self.cookie_header();
        if !cookie.is_empty() {
            req = req.header("cookie", cookie);
        }
        for (k, v) in headers {
            req = req.header(*k, v);
        }
        if let Some(ct) = content_type {
            req = req.header("content-type", ct);
        }
        let resp = req.body(body).send().await.unwrap();
        let status = resp.status();
        let headers = resp.headers().clone();
        for v in headers.get_all("set-cookie") {
            let text = v.to_str().unwrap();
            let first = text.split(';').next().unwrap();
            let (k, val) = first.split_once('=').unwrap();
            let mut jar = self.cookies.lock().unwrap();
            if text.contains("Max-Age=0") {
                jar.remove(k);
            } else {
                jar.insert(k.to_string(), val.to_string());
            }
        }
        Reply { status, headers, body: resp.bytes().await.unwrap() }
    }

    async fn get(&self, path: &str) -> Reply {
        self.send(Method::GET, path, &[], None, vec![]).await
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>, extra: &[(&str, String)]) -> Reply {
        let mut headers: Vec<(&str, String)> = vec![("x-csrf-token", self.csrf.lock().unwrap().clone())];
        headers.extend(extra.iter().map(|(k, v)| (*k, v.clone())));
        match body {
            Some(b) => self.send(method, path, &headers, Some("application/json"), serde_json::to_vec(&b).unwrap()).await,
            None => self.send(method, path, &headers, None, vec![]).await,
        }
    }

    async fn post(&self, path: &str, body: Value) -> Reply {
        self.call(Method::POST, path, Some(body), &[]).await
    }

    /// Fetch the pre-login CSRF token (and its cookie).
    async fn prelogin(&self) -> bool {
        let r = self.get("/api/v1/auth/csrf").await;
        *self.csrf.lock().unwrap() = r.json()["csrf_token"].as_str().unwrap_or("").to_string();
        r.json()["needs_setup"].as_bool().unwrap_or(false)
    }

    async fn sign_in(&self, user: &str, password: &str) -> Reply {
        self.prelogin().await;
        let r = self.post("/api/v1/auth/login", json!({"username": user, "password": password})).await;
        if r.json()["state"] == "done" {
            *self.csrf.lock().unwrap() = r.json()["session"]["csrf_token"].as_str().unwrap().to_string();
        }
        r
    }

    async fn setup(&self, user: &str) -> Reply {
        self.prelogin().await;
        let r = self.post("/api/v1/auth/setup", json!({"username": user, "password": PASSWORD})).await;
        *self.csrf.lock().unwrap() = r.json()["session"]["csrf_token"].as_str().unwrap_or("").to_string();
        r
    }
}

fn day(date: &str, flags: [bool; 5]) -> Value {
    json!({"date": date, "fajr": flags[0], "dhuhr": flags[1], "asr": flags[2], "maghrib": flags[3], "isha": flags[4], "notes": null})
}

#[tokio::test]
async fn health_endpoints_and_security_headers() {
    let l = start().await;
    let b = Browser::new(&l);
    assert_eq!(b.get("/health/live").await.status, StatusCode::OK);
    let ready = b.get("/health/ready").await;
    assert_eq!((ready.status, ready.json()["status"].as_str()), (StatusCode::OK, Some("ready")));
    let api = b.get("/api/v1/auth/csrf").await;
    assert_eq!(api.header("cache-control"), "no-store");
    for r in [&api, &b.get("/").await, &b.get("/health/live").await] {
        assert!(r.header("content-security-policy").contains("script-src 'self' 'wasm-unsafe-eval'"));
        assert_eq!(r.header("x-content-type-options"), "nosniff");
        assert_eq!(r.header("x-frame-options"), "DENY");
        assert!(r.header("x-request-id").starts_with("r-"));
        assert_eq!(r.header("referrer-policy"), "no-referrer");
    }
    assert!(!api.header("strict-transport-security").is_empty() == l.app.settings.secure_cookies);
}

#[tokio::test]
async fn unknown_routes_wrong_methods_and_malformed_bodies_use_problem_json() {
    let l = start().await;
    let b = Browser::new(&l);
    let r = b.get("/api/v1/nothing-here").await;
    assert_eq!((r.status, r.code()), (StatusCode::NOT_FOUND, "not_found".to_string()));
    assert_eq!(r.header("content-type"), "application/problem+json");
    assert!(r.json()["request_id"].as_str().unwrap().starts_with("r-"));
    assert_eq!(b.send(Method::DELETE, "/api/v1/auth/csrf", &[], None, vec![]).await.status, StatusCode::METHOD_NOT_ALLOWED);
    b.setup("sara").await;
    let wrong_type = b.send(Method::POST, "/api/v1/prayer-records", &[("x-csrf-token", b.token())], Some("text/plain"), b"{}".to_vec()).await;
    assert_eq!(wrong_type.status, StatusCode::BAD_REQUEST);
    let garbage = b.send(Method::POST, "/api/v1/prayer-records", &[("x-csrf-token", b.token())], Some("application/json"), b"{not json".to_vec()).await;
    assert_eq!(garbage.status, StatusCode::BAD_REQUEST);
    let extra = b.post("/api/v1/prayer-records", json!({"date":"2026-11-01","fajr":true,"dhuhr":true,"asr":true,"maghrib":true,"isha":true,"user_id":7})).await;
    assert_eq!(extra.status, StatusCode::BAD_REQUEST, "unknown fields are refused");
    let huge = b.send(Method::POST, "/api/v1/prayer-records", &[("x-csrf-token", b.token())], Some("application/json"), vec![b' '; 100_000]).await;
    assert_eq!(huge.status, StatusCode::PAYLOAD_TOO_LARGE);
    let invalid = b.post("/api/v1/prayer-records", day("2030-01-01", [true; 5])).await;
    assert_eq!((invalid.status, invalid.code()), (StatusCode::UNPROCESSABLE_ENTITY, "validation_failed".to_string()));
    assert_eq!(invalid.json()["errors"][0]["field"], "date");
}

#[tokio::test]
async fn setup_login_csrf_and_session_rules() {
    let l = start().await;
    let b = Browser::new(&l);
    assert!(b.prelogin().await, "a fresh installation asks for set-up");
    let no_header = b
        .send(Method::POST, "/api/v1/auth/setup", &[], Some("application/json"), serde_json::to_vec(&json!({"username":"sara","password":PASSWORD})).unwrap())
        .await;
    assert_eq!((no_header.status, no_header.code()), (StatusCode::FORBIDDEN, "csrf_failed".to_string()), "login-form CSRF");
    let wrong = b
        .send(
            Method::POST,
            "/api/v1/auth/setup",
            &[("x-csrf-token", "forged".into())],
            Some("application/json"),
            serde_json::to_vec(&json!({"username":"sara","password":PASSWORD})).unwrap(),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::FORBIDDEN);
    let evil = b
        .send(
            Method::POST,
            "/api/v1/auth/setup",
            &[("x-csrf-token", b.token()), ("origin", "http://evil.test".into())],
            Some("application/json"),
            serde_json::to_vec(&json!({"username":"sara","password":PASSWORD})).unwrap(),
        )
        .await;
    assert_eq!((evil.status, evil.code()), (StatusCode::FORBIDDEN, "csrf_failed".to_string()), "cross-site Origin is refused");

    assert_eq!(b.get("/api/v1/session").await.status, StatusCode::UNAUTHORIZED);
    let ok = b.setup("sara").await;
    assert_eq!(ok.status, StatusCode::CREATED);
    let cookie = b.cookies.lock().unwrap().get("ibadah_session").cloned().unwrap();
    assert!(ok.header("set-cookie").contains("HttpOnly") && ok.header("set-cookie").contains("SameSite=Strict"));
    assert!(cookie.len() >= 43);
    let s = b.get("/api/v1/session").await;
    assert_eq!(s.status, StatusCode::OK);
    assert_eq!(s.json()["user"]["role"], "admin");
    assert!(s.json()["permissions"].as_array().unwrap().iter().any(|p| p == "users.manage"));
    assert!(s.json().get("password_hash").is_none());

    // signed-in POST needs the session token, not just the cookie
    let no_token = b.send(Method::POST, "/api/v1/session/refresh-activity", &[], None, vec![]).await;
    assert_eq!((no_token.status, no_token.code()), (StatusCode::FORBIDDEN, "csrf_failed".to_string()));
    assert_eq!(b.call(Method::POST, "/api/v1/session/refresh-activity", None, &[]).await.status, StatusCode::OK);

    // wrong password: one generic error, identical for unknown names
    let b2 = Browser::new(&l);
    let bad = b2.sign_in("sara", "wrong password!").await;
    let unknown = b2.sign_in("nobody", "wrong password!").await;
    assert_eq!((bad.status, bad.code()), (StatusCode::UNAUTHORIZED, "bad_credentials".to_string()));
    assert_eq!(bad.json()["title"], unknown.json()["title"]);
    // set-up is closed now
    assert_eq!(b2.setup("intruder").await.status, StatusCode::CONFLICT);
    // sign out invalidates on the server even if the cookie is replayed
    let token = format!("ibadah_session={cookie}");
    assert_eq!(b.call(Method::POST, "/api/v1/auth/logout", None, &[]).await.status, StatusCode::NO_CONTENT);
    let replay = b.http.get(format!("{}/api/v1/session", l.base)).header("cookie", token).send().await.unwrap();
    assert_eq!(replay.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn idle_session_expires_on_the_server() {
    let l = start().await;
    let b = Browser::new(&l);
    b.setup("sara").await;
    assert_eq!(b.get("/api/v1/session").await.status, StatusCode::OK);
    l.app.clock.advance(21 * 60);
    let r = b.get("/api/v1/session").await;
    assert_eq!((r.status, r.code()), (StatusCode::UNAUTHORIZED, "not_authenticated".to_string()));
}

#[tokio::test]
async fn records_use_etag_if_match_and_idempotency_keys() {
    let l = start().await;
    let b = Browser::new(&l);
    b.setup("sara").await;
    let create =
        b.call(Method::POST, "/api/v1/prayer-records", Some(day("2026-11-01", [true, false, false, false, false])), &[("idempotency-key", "k1".into())]).await;
    assert_eq!(create.status, StatusCode::CREATED);
    let id = create.json()["id"].as_i64().unwrap();
    assert_eq!(create.header("location"), format!("/api/v1/prayer-records/{id}"));
    assert_eq!(create.header("etag"), "\"1\"");
    let replay =
        b.call(Method::POST, "/api/v1/prayer-records", Some(day("2026-11-01", [true, false, false, false, false])), &[("idempotency-key", "k1".into())]).await;
    assert_eq!((replay.status, replay.json()["id"].as_i64()), (StatusCode::CREATED, Some(id)), "same key, same record");
    let different = b.call(Method::POST, "/api/v1/prayer-records", Some(day("2026-11-02", [true; 5])), &[("idempotency-key", "k1".into())]).await;
    assert_eq!((different.status, different.code()), (StatusCode::CONFLICT, "conflict".to_string()));
    let dup = b.post("/api/v1/prayer-records", day("2026-11-01", [true; 5])).await;
    assert_eq!((dup.status, dup.code()), (StatusCode::CONFLICT, "duplicate".to_string()));

    let get = b.get(&format!("/api/v1/prayer-records/{id}")).await;
    assert_eq!((get.header("etag"), get.json()["row_version"].as_i64()), ("\"1\"".to_string(), Some(1)));
    let path = format!("/api/v1/prayer-records/{id}");
    assert_eq!(b.call(Method::PATCH, &path, Some(day("2026-11-01", [true; 5])), &[]).await.status.as_u16(), 428, "If-Match is required");
    let patched = b.call(Method::PATCH, &path, Some(day("2026-11-01", [true; 5])), &[("if-match", "\"1\"".into())]).await;
    assert_eq!((patched.status, patched.header("etag")), (StatusCode::OK, "\"2\"".to_string()));
    let stale = b.call(Method::PATCH, &path, Some(day("2026-11-01", [false; 5])), &[("if-match", "\"1\"".into())]).await;
    assert_eq!((stale.status.as_u16(), stale.code(), stale.header("etag")), (412, "stale_version".to_string(), "\"2\"".to_string()));
    assert_eq!(b.call(Method::DELETE, &path, None, &[("if-match", "\"1\"".into())]).await.status.as_u16(), 412);
    assert_eq!(b.call(Method::DELETE, &path, None, &[("if-match", "\"2\"".into())]).await.status, StatusCode::NO_CONTENT);
    assert_eq!(b.get(&path).await.status, StatusCode::NOT_FOUND);
    assert_eq!(b.get("/api/v1/prayer-records/abc").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn query_engine_endpoints() {
    let l = start().await;
    let b = Browser::new(&l);
    b.setup("sara").await;
    for (d, f) in [("2026-11-01", [true; 5]), ("2026-11-02", [false; 5]), ("2026-11-03", [true, true, false, false, false])] {
        assert_eq!(b.post("/api/v1/prayer-records", day(d, f)).await.status, StatusCode::CREATED);
    }
    let schema = b.get("/api/v1/query/prayers/schema").await.json();
    assert!(schema["fields"].as_array().unwrap().iter().any(|f| f["id"] == "date"));
    assert!(schema.to_string().find("prayer_date").is_none(), "column names never reach the browser");
    let q = b.post("/api/v1/query/prayers", json!({"filter": {"type":"rule","field":"completed","op":"GREATER_THAN_OR_EQUAL","value":2}, "sort":[{"field":"date","descending":false}], "page":{"mode":"offset","page":1,"size":10}, "totals":true})).await.json();
    assert_eq!(q["total"], 2);
    assert_eq!(q["rows"][0]["date"], "2026-11-01");
    assert_eq!(q["totals"]["completed"], 7);
    let bad = b.post("/api/v1/query/prayers", json!({"filter": {"type":"rule","field":"user_id","op":"EQUALS","value":1}})).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    let m = b.post("/api/v1/query/prayers/metrics", json!({"metrics":["overview"]})).await.json();
    assert_eq!(m["values"]["overview"]["tracked_days"], 3);
    assert_eq!(b.post("/api/v1/query/users", json!({})).await.status, StatusCode::OK, "the first person is an administrator");
    assert_eq!(b.post("/api/v1/query/nope", json!({})).await.status, StatusCode::NOT_FOUND);
    let saved = b
        .call(
            Method::POST,
            "/api/v1/saved-queries?module=prayers",
            Some(json!({"name":"Full days","request":{"filter":{"type":"rule","field":"completed","op":"EQUALS","value":5}}})),
            &[],
        )
        .await;
    assert_eq!(saved.status, StatusCode::CREATED);
    assert_eq!(b.get("/api/v1/saved-queries?module=prayers").await.json().as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn permissions_are_enforced_by_the_server_not_the_menu() {
    let l = start().await;
    let admin = Browser::new(&l);
    admin.setup("root").await;
    let created = admin.post("/api/v1/users", json!({"username":"sara","password":PASSWORD,"role":"member"})).await;
    assert_eq!(created.status, StatusCode::CREATED);
    let member = Browser::new(&l);
    assert_eq!(member.sign_in("sara", PASSWORD).await.status, StatusCode::OK);
    let anon = Browser::new(&l);
    anon.prelogin().await;
    let admin_routes: Vec<(Method, &str)> = vec![
        (Method::GET, "/api/v1/users/1"),
        (Method::POST, "/api/v1/users"),
        (Method::GET, "/api/v1/roles"),
        (Method::GET, "/api/v1/security"),
        (Method::GET, "/api/v1/backups"),
        (Method::POST, "/api/v1/backups"),
        (Method::POST, "/api/v1/users/1/erase"),
    ];
    for (m, p) in &admin_routes {
        let body = (*m == Method::POST && *p != "/api/v1/backups").then(|| json!({}));
        let r = member.call(m.clone(), p, body.clone(), &[]).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "member on {m} {p}");
        let r = anon.call(m.clone(), p, body, &[]).await;
        assert!(matches!(r.status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN), "anonymous on {m} {p}: {}", r.status);
    }
    for module in ["users", "audit_log", "change_log"] {
        assert_eq!(member.post(&format!("/api/v1/query/{module}"), json!({})).await.status, StatusCode::FORBIDDEN, "{module}");
        assert_eq!(member.post(&format!("/api/v1/exports/{module}"), json!({})).await.status, StatusCode::FORBIDDEN, "{module} export");
    }
    // the denial was written to the audit log
    let audit = admin.post("/api/v1/query/audit_log", json!({"filter":{"type":"rule","field":"event","op":"EQUALS","value":"permission_denied"}})).await.json();
    assert!(audit["total"].as_i64().unwrap() >= 1);
    // a member's records are invisible to the administrator
    assert_eq!(member.post("/api/v1/prayer-records", day("2026-11-01", [true; 5])).await.status, StatusCode::CREATED);
    assert_eq!(admin.post("/api/v1/query/prayers", json!({})).await.json()["total"], 0);
}

#[tokio::test]
async fn two_step_verification_over_http() {
    let l = start().await;
    let b = Browser::new(&l);
    b.setup("sara").await;
    let enrol = b.call(Method::POST, "/api/v1/me/mfa/totp", None, &[]).await;
    assert_eq!(enrol.status, StatusCode::CREATED);
    let secret = enrol.json()["secret"].as_str().unwrap().to_string();
    let code = |s: &str| {
        let bytes = totp_rs::Secret::Encoded(s.to_string()).to_bytes().unwrap();
        totp_rs::TOTP::new(totp_rs::Algorithm::SHA1, 6, 1, 30, bytes, None, "x".into()).unwrap().generate_current().unwrap()
    };
    let confirm = b.post("/api/v1/me/mfa/totp/confirm", json!({"code": code(&secret)})).await;
    assert_eq!(confirm.status, StatusCode::OK);
    assert_eq!(confirm.json()["codes"].as_array().unwrap().len(), 10);

    let b2 = Browser::new(&l);
    let login = b2.sign_in("sara", PASSWORD).await;
    assert_eq!(login.json()["state"], "mfa_required");
    let pending = b2.get("/api/v1/session").await;
    assert_eq!((pending.status, pending.code()), (StatusCode::UNAUTHORIZED, "mfa_required".to_string()), "a pending session cannot use the app");
    assert_eq!(b2.get("/api/v1/prayer-records/1").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(b2.get("/").await.text(), "PUBLIC LOADER", "and is not given the protected bundle");
    // the reply carries the pending session's CSRF token for the verify call
    *b2.csrf.lock().unwrap() = login.json()["csrf_token"].as_str().expect("csrf token in the MFA reply").to_string();
    let wrong = b2.post("/api/v1/auth/mfa/verify", json!({"code":"000001"})).await;
    assert!(wrong.status == StatusCode::UNPROCESSABLE_ENTITY || code(&secret) == "000001");
    let ok = b2.post("/api/v1/auth/mfa/verify", json!({"code": code(&secret)})).await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(b2.get("/api/v1/session").await.status, StatusCode::OK);
    assert_eq!(b2.get("/").await.text(), "PROTECTED LOADER");
}

#[tokio::test]
async fn static_bundles_are_split_between_public_and_protected() {
    let l = start().await;
    let b = Browser::new(&l);
    let home = b.get("/").await;
    assert_eq!((home.status, home.text()), (StatusCode::OK, "PUBLIC LOADER".to_string()));
    assert_eq!(home.header("cache-control"), "no-cache");
    assert_eq!(b.get("/settings/security").await.text(), "PUBLIC LOADER", "any page route gets the shell, the app decides");
    let js = b.get("/assets/public/app-1234.js").await;
    assert_eq!(js.status, StatusCode::OK);
    assert_eq!(js.header("cache-control"), "public, max-age=31536000, immutable");
    assert_eq!(js.header("content-type"), "text/javascript; charset=utf-8");
    let br = b.send(Method::GET, "/assets/public/app-1234.js", &[("accept-encoding", "gzip, br".into())], None, vec![]).await;
    assert_eq!((br.header("content-encoding"), br.header("vary"), br.text()), ("br".to_string(), "accept-encoding".to_string(), "BROTLI BYTES".to_string()));
    // protected bundle: refused before sign-in
    assert_eq!(b.get("/assets/protected/secret-9876.wasm").await.status, StatusCode::UNAUTHORIZED);
    // path tricks never leave the dist folder
    for bad in [
        "/assets/public/../protected/index.html",
        "/assets/public/%2e%2e/protected/index.html",
        "/assets/public/..%2f..%2fdata%2fpersonal_ibadah_record.db",
        "/index.html",
        "/data/personal_ibadah_record.db",
    ] {
        let r = b.get(bad).await;
        assert!(r.status == StatusCode::NOT_FOUND || r.status == StatusCode::UNAUTHORIZED, "{bad} -> {}", r.status);
        assert!(!r.text().contains("PROTECTED LOADER") && !r.text().contains("SQLite"), "{bad}");
    }
    b.setup("sara").await;
    assert_eq!(b.get("/").await.text(), "PROTECTED LOADER", "signed-in people get the app bundle");
    let wasm = b.get("/assets/protected/secret-9876.wasm").await;
    assert_eq!((wasm.status, wasm.text()), (StatusCode::OK, "WASM BYTES".to_string()));
    assert_eq!(wasm.header("content-type"), "application/wasm");
    assert!(wasm.header("cache-control").starts_with("private"));
    assert_eq!(b.send(Method::POST, "/", &[], None, vec![]).await.status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn rate_limit_answers_429_with_retry_after() {
    let l = start().await;
    l.server.as_ref().unwrap().state.limiter.set_max_for_tests(Some(5));
    let b = Browser::new(&l);
    let mut last = None;
    for _ in 0..8 {
        last = Some(b.get("/api/v1/auth/csrf").await);
    }
    let r = last.unwrap();
    assert_eq!((r.status, r.code()), (StatusCode::TOO_MANY_REQUESTS, "rate_limited".to_string()));
    assert!(r.header("retry-after").parse::<u64>().unwrap() >= 1);
    assert_eq!(b.get("/health/live").await.status, StatusCode::OK, "other classes are unaffected");
}

#[tokio::test]
async fn import_export_and_jobs_over_http() {
    let l = start().await;
    let b = Browser::new(&l);
    b.setup("sara").await;
    let template = b.get("/api/v1/imports/prayers/template").await;
    assert_eq!(template.status, StatusCode::OK);
    assert!(template.header("content-disposition").contains("prayers-template.csv"));
    let csv = format!("{}2026-11-01,yes,yes,yes,yes,yes,hello\n2026-11-02,no,no,no,no,no,\n", template.text());
    let csrf = b.token();
    let post = |path: &str, body: String, ct: &'static str| {
        let (b, csrf, path) = (&b, csrf.clone(), path.to_string());
        async move { b.send(Method::POST, &path, &[("x-csrf-token", csrf)], Some(ct), body.into_bytes()).await }
    };
    let wrong_type = post("/api/v1/imports/prayers", csv.clone(), "application/json").await;
    assert_eq!(wrong_type.status, StatusCode::BAD_REQUEST);
    let preview = post("/api/v1/imports/prayers?dry_run=true", csv.clone(), "text/csv").await.json();
    assert_eq!((preview["new_rows"].as_i64(), preview["can_commit"].as_bool()), (Some(2), Some(true)));
    assert_eq!(b.post("/api/v1/query/prayers", json!({})).await.json()["total"], 0, "a preview saves nothing");
    let done = post("/api/v1/imports/prayers", csv.clone(), "text/csv").await.json();
    assert_eq!((done["inserted"].as_i64(), done["replaced"].as_i64()), (Some(2), Some(0)));
    let again = post("/api/v1/imports/prayers", csv, "text/csv").await;
    assert_eq!(again.status, StatusCode::UNPROCESSABLE_ENTITY, "no duplicates on a second upload");
    let export = b.post("/api/v1/exports/prayers", json!({})).await;
    assert_eq!(export.status, StatusCode::OK);
    assert!(export.header("content-type").starts_with("text/csv") && export.text().contains("2026-11-01,true,true,true,true,true,hello"));
    assert_eq!(b.get("/api/v1/reports/summary.csv").await.status, StatusCode::OK);
    // a queued export: 202-style job resource, visible only to its owner
    let user = backend::services::account::actor_for_user(&l.app, 1, "t").await.unwrap();
    let accepted = backend::jobs::enqueue_export(&l.app, &user, "prayers", &Default::default()).await.unwrap();
    backend::jobs::run_pending(&l.app).await.unwrap();
    let job = b.get(&accepted.status_url).await.json();
    assert_eq!(job["status"], "succeeded");
    let file = b.get(job["result_url"].as_str().unwrap()).await;
    assert_eq!(file.status, StatusCode::OK);
    assert_eq!(file.text().lines().count(), 3);
    assert_eq!(b.get("/api/v1/jobs/job-nope").await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn backups_over_http_need_confirmation() {
    let l = start().await;
    let b = Browser::new(&l);
    b.setup("root").await;
    assert_eq!(b.post("/api/v1/prayer-records", day("2026-11-01", [true; 5])).await.status, StatusCode::CREATED);
    let made = b.call(Method::POST, "/api/v1/backups", None, &[]).await;
    assert_eq!(made.status, StatusCode::CREATED);
    let name = made.json()["name"].as_str().unwrap().to_string();
    assert_eq!(b.get("/api/v1/backups").await.json().as_array().unwrap().len(), 1);
    let file = b.get(&format!("/api/v1/backups/{name}/download")).await;
    assert!(file.body.starts_with(b"SQLite format 3"), "a real database file");
    assert_eq!(b.get("/api/v1/backups/..%2f..%2fetc%2fpasswd/download").await.status, StatusCode::NOT_FOUND);
    let no_confirm = b.post(&format!("/api/v1/backups/{name}/restore"), json!({"confirm": false})).await;
    assert_eq!(no_confirm.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(b.post("/api/v1/me/data/clear", json!({"confirm": true})).await.status, StatusCode::NO_CONTENT);
    assert_eq!(b.post("/api/v1/query/prayers", json!({})).await.json()["total"], 0);
    let restored = b.post(&format!("/api/v1/backups/{name}/restore"), json!({"confirm": true})).await;
    assert_eq!(restored.status, StatusCode::OK);
    assert_eq!(b.get("/api/v1/session").await.status, StatusCode::UNAUTHORIZED, "everyone is signed out after a restore");
    let again = Browser::new(&l);
    assert_eq!(again.sign_in("root", PASSWORD).await.status, StatusCode::OK);
    assert_eq!(again.post("/api/v1/query/prayers", json!({})).await.json()["total"], 1);
}

#[tokio::test]
async fn server_shuts_down_cleanly() {
    let mut l = start().await;
    let addr = l.base.clone();
    assert_eq!(reqwest::get(format!("{addr}/health/live")).await.unwrap().status(), StatusCode::OK);
    l.server.take().unwrap().stop().await;
    assert!(reqwest::get(format!("{addr}/health/live")).await.is_err());
}
