//! Thin handlers: parse the request, call one service, map the answer. No business rules.

pub mod auth;
pub mod backups;
pub mod health;
pub mod io;
pub mod jobs;
pub mod me;
pub mod query;
pub mod records;
pub mod users;

use hyper::StatusCode;
use serde::Serialize;

use crate::http::Resp;

pub fn created<T: Serialize>(value: &T, location: &str, version: i64) -> Resp {
    Resp::json(StatusCode::CREATED, value).with("location", location).with("etag", &format!("\"{version}\""))
}

pub fn with_etag<T: Serialize>(value: &T, version: i64) -> Resp {
    Resp::ok(value).with("etag", &format!("\"{version}\""))
}

pub fn csv_download(name: &str, csv: String) -> Resp {
    Resp::text(StatusCode::OK, "text/csv; charset=utf-8", csv).with("content-disposition", &format!("attachment; filename=\"{name}\""))
}
