//! What a handler receives: the request plus everything the middleware worked out.

use std::collections::HashMap;
use std::sync::Arc;

use auth::sessions::Session;
use auth::Actor;
use backend::{App, ServiceError};
use serde::de::DeserializeOwned;

use crate::http::Req;
use crate::router::Fail;

pub struct Ctx {
    pub app: Arc<App>,
    pub req: Req,
    pub params: HashMap<String, String>,
    pub session: Option<Session>,
    pub actor: Option<Actor>,
    pub ip: Option<String>,
    /// The session cookie the browser sent (used to rotate at sign-in).
    pub old_token: Option<String>,
}

impl Ctx {
    pub fn actor(&self) -> Result<&Actor, Fail> {
        self.actor.as_ref().ok_or(Fail::Service(ServiceError::Unauthenticated))
    }

    pub fn session(&self) -> Result<&Session, Fail> {
        self.session.as_ref().ok_or(Fail::Service(ServiceError::Unauthenticated))
    }

    /// Parse a JSON body (must be `application/json`).
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, Fail> {
        let ct = self.req.header("content-type").unwrap_or("").to_ascii_lowercase();
        if !ct.starts_with("application/json") {
            return Err(Fail::BadRequest("Send the request as application/json.".into()));
        }
        serde_json::from_slice(&self.req.body).map_err(|_| Fail::BadRequest("The request body is not valid.".into()))
    }

    /// Empty bodies count as `{}` for commands without input.
    pub fn json_or_default<T: DeserializeOwned + Default>(&self) -> Result<T, Fail> {
        if self.req.body.is_empty() {
            Ok(T::default())
        } else {
            self.json()
        }
    }

    pub fn csv_body(&self) -> Result<&[u8], Fail> {
        let ct = self.req.header("content-type").unwrap_or("").to_ascii_lowercase();
        if !ct.starts_with("text/csv") {
            return Err(Fail::BadRequest("Send the file as text/csv.".into()));
        }
        Ok(&self.req.body)
    }

    pub fn param(&self, name: &str) -> Result<&str, Fail> {
        self.params.get(name).map(String::as_str).ok_or(Fail::Service(ServiceError::NotFound))
    }

    /// A numeric path parameter; anything else is simply "not found".
    pub fn id(&self, name: &str) -> Result<i64, Fail> {
        self.param(name)?.parse().map_err(|_| Fail::Service(ServiceError::NotFound))
    }

    /// `If-Match: "3"` (also accepts 3 without quotes).
    pub fn if_match(&self) -> Option<i64> {
        self.req.header("if-match")?.trim().trim_matches('"').parse().ok()
    }

    pub fn idempotency_key(&self) -> Option<&str> {
        self.req.header("idempotency-key")
    }

    pub fn query(&self, key: &str) -> Option<&str> {
        self.req.query.get(key).map(String::as_str)
    }
}
