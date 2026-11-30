//! HTTP client for the gateway's JSON API (`/api/v1`). The browser sends the session cookie by itself;
//! this adds the CSRF header to state-changing calls, retries safe calls with backoff, and turns
//! problem+json answers into messages. Types come from `shared`: the same on both sides.

use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::Serialize;
use shared::errors::{FieldError, Problem};

use super::browser;

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub status: u16,
    pub code: String,
    pub message: String,
    pub errors: Vec<FieldError>,
    /// The version the server holds, when the answer was 412.
    pub current_version: Option<i64>,
}

impl Failure {
    fn local(message: &str) -> Failure {
        Failure { status: 0, code: "network".into(), message: message.into(), errors: vec![], current_version: None }
    }

    /// 401 that means "your session ended" (not "wrong password").
    pub fn is_session_expired(&self) -> bool {
        self.status == 401 && self.code == "not_authenticated"
    }

    pub fn is_mfa_required(&self) -> bool {
        self.status == 401 && self.code == "mfa_required"
    }

    pub fn is_stale(&self) -> bool {
        self.status == 412
    }

    /// The message for one field, if the server named it.
    pub fn field(&self, name: &str) -> Option<String> {
        self.errors.iter().find(|e| e.field == name).map(|e| e.message.clone())
    }

    pub fn from_problem(status: u16, p: Problem, etag: Option<i64>) -> Failure {
        let message = p.message();
        Failure { status, code: p.code, message, errors: p.errors, current_version: etag }
    }
}

pub type ApiResult<T> = Result<T, Failure>;

#[derive(Clone, Debug, Default)]
pub struct Api {
    base: String,
    csrf: Option<String>,
    client: reqwest::Client,
}

/// Extra request headers for versioned and idempotent calls.
#[derive(Clone, Debug, Default)]
pub struct Opts {
    pub if_match: Option<i64>,
    pub idempotency_key: Option<String>,
    pub query: Option<String>,
}

impl Opts {
    pub fn if_match(version: i64) -> Self {
        Self { if_match: Some(version), ..Self::default() }
    }

    pub fn idempotent() -> Self {
        Self { idempotency_key: Some(browser::new_idempotency_key()), ..Self::default() }
    }

    pub fn query(q: &str) -> Self {
        Self { query: Some(q.to_string()), ..Self::default() }
    }
}

pub struct Raw {
    pub status: u16,
    pub bytes: Vec<u8>,
    pub content_disposition: Option<String>,
    pub location: Option<String>,
}

impl Api {
    pub fn new(base: String) -> Api {
        Api { base, csrf: None, client: reqwest::Client::new() }
    }

    pub fn with_csrf(&self, token: &str) -> Api {
        Api { csrf: Some(token.to_string()), ..self.clone() }
    }

    async fn once(&self, method: &Method, path: &str, body: &Option<(&'static str, Vec<u8>)>, opts: &Opts) -> ApiResult<Raw> {
        let url = format!("{}/api/v1{}{}", self.base, path, opts.query.as_ref().map(|q| format!("?{q}")).unwrap_or_default());
        let mut req = self.client.request(method.clone(), url);
        if *method != Method::GET {
            if let Some(t) = &self.csrf {
                req = req.header("x-csrf-token", t);
            }
        }
        if let Some(v) = opts.if_match {
            req = req.header("if-match", format!("\"{v}\""));
        }
        if let Some(k) = &opts.idempotency_key {
            req = req.header("idempotency-key", k);
        }
        if let Some((ct, bytes)) = body {
            req = req.header("content-type", *ct).body(bytes.clone());
        }
        let resp = req.send().await.map_err(|_| Failure::local("Could not reach the server. Check your connection and try again."))?;
        let status = resp.status().as_u16();
        let header = |n: &str| resp.headers().get(n).and_then(|v| v.to_str().ok()).map(String::from);
        let etag = header("etag").and_then(|e| e.trim_matches('"').parse::<i64>().ok());
        let content_disposition = header("content-disposition");
        let location = header("location");
        let bytes = resp.bytes().await.map_err(|_| Failure::local("The connection dropped. Try again."))?.to_vec();
        if (200..300).contains(&status) {
            return Ok(Raw { status, bytes, content_disposition, location });
        }
        Err(match serde_json::from_slice::<Problem>(&bytes) {
            Ok(p) => Failure::from_problem(status, p, etag),
            Err(_) => Failure {
                status,
                code: "error".into(),
                message: format!("The server answered with an error ({status})."),
                errors: vec![],
                current_version: etag,
            },
        })
    }

    /// Safe calls are retried up to 3 times with backoff on network errors and 5xx; others are sent once.
    async fn send(&self, method: Method, path: &str, body: Option<(&'static str, Vec<u8>)>, opts: Opts) -> ApiResult<Raw> {
        let attempts = if method == Method::GET { 3 } else { 1 };
        let mut last = None;
        for i in 0..attempts {
            match self.once(&method, path, &body, &opts).await {
                Ok(r) => return Ok(r),
                Err(f) if f.status == 0 || f.status >= 500 => {
                    last = Some(f);
                    browser::sleep(300 * 2u32.pow(i as u32)).await;
                }
                Err(f) => return Err(f),
            }
        }
        Err(last.unwrap_or_else(|| Failure::local("Could not reach the server.")))
    }

    fn parse<T: DeserializeOwned>(raw: &Raw) -> ApiResult<T> {
        serde_json::from_slice(&raw.bytes).map_err(|_| Failure::local("The server sent an answer the app could not read."))
    }

    fn json_body<B: Serialize>(body: &B) -> ApiResult<Option<(&'static str, Vec<u8>)>> {
        Ok(Some(("application/json", serde_json::to_vec(body).map_err(|_| Failure::local("The request could not be prepared."))?)))
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        Self::parse(&self.send(Method::GET, path, None, Opts::default()).await?)
    }

    pub async fn get_opts<T: DeserializeOwned>(&self, path: &str, opts: Opts) -> ApiResult<T> {
        Self::parse(&self.send(Method::GET, path, None, opts).await?)
    }

    pub async fn get_raw(&self, path: &str) -> ApiResult<Raw> {
        self.send(Method::GET, path, None, Opts::default()).await
    }

    pub async fn post<B: Serialize, T: DeserializeOwned>(&self, path: &str, body: &B, opts: Opts) -> ApiResult<T> {
        Self::parse(&self.send(Method::POST, path, Self::json_body(body)?, opts).await?)
    }

    pub async fn post_raw<B: Serialize>(&self, path: &str, body: &B, opts: Opts) -> ApiResult<Raw> {
        self.send(Method::POST, path, Self::json_body(body)?, opts).await
    }

    pub async fn post_unit<B: Serialize>(&self, path: &str, body: &B) -> ApiResult<()> {
        self.send(Method::POST, path, Self::json_body(body)?, Opts::default()).await.map(|_| ())
    }

    pub async fn post_empty<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        Self::parse(&self.send(Method::POST, path, None, Opts::default()).await?)
    }

    pub async fn post_empty_unit(&self, path: &str) -> ApiResult<()> {
        self.send(Method::POST, path, None, Opts::default()).await.map(|_| ())
    }

    pub async fn patch<B: Serialize, T: DeserializeOwned>(&self, path: &str, body: &B, opts: Opts) -> ApiResult<T> {
        Self::parse(&self.send(Method::PATCH, path, Self::json_body(body)?, opts).await?)
    }

    pub async fn delete(&self, path: &str, opts: Opts) -> ApiResult<()> {
        self.send(Method::DELETE, path, None, opts).await.map(|_| ())
    }

    pub async fn post_csv<T: DeserializeOwned>(&self, path: &str, csv: Vec<u8>, query: &str) -> ApiResult<T> {
        Self::parse(&self.send(Method::POST, path, Some(("text/csv", csv)), Opts::query(query)).await?)
    }
}

/// The file name a download should get (from `Content-Disposition`), with a fallback.
pub fn file_name(raw: &Raw, fallback: &str) -> String {
    raw.content_disposition
        .as_deref()
        .and_then(|d| d.split("filename=").nth(1))
        .map(|n| n.trim().trim_matches('"').to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_from_problem_json() {
        let p = Problem {
            kind: "x".into(),
            title: "Some fields need attention".into(),
            status: 422,
            code: "validation_failed".into(),
            request_id: "r".into(),
            errors: vec![FieldError { field: "date".into(), code: "invalid".into(), message: "Enter a valid date".into() }],
        };
        let f = Failure::from_problem(422, p, None);
        assert_eq!((f.message.as_str(), f.field("date").as_deref(), f.field("x")), ("Enter a valid date", Some("Enter a valid date"), None));
        let stale = Failure::from_problem(
            412,
            Problem { kind: "x".into(), title: "t".into(), status: 412, code: "stale_version".into(), request_id: "r".into(), errors: vec![] },
            Some(4),
        );
        assert!(stale.is_stale() && stale.current_version == Some(4));
        let expired = Failure { status: 401, code: "not_authenticated".into(), message: "m".into(), errors: vec![], current_version: None };
        let wrong = Failure { code: "bad_credentials".into(), ..expired.clone() };
        assert!(expired.is_session_expired() && !wrong.is_session_expired(), "a wrong password is not an expired session");
    }

    #[test]
    fn download_names() {
        let raw = Raw { status: 200, bytes: vec![], content_disposition: Some("attachment; filename=\"prayer-records.csv\"".into()), location: None };
        assert_eq!(file_name(&raw, "x.csv"), "prayer-records.csv");
        let none = Raw { content_disposition: None, ..raw };
        assert_eq!(file_name(&none, "fallback.csv"), "fallback.csv");
    }
}
