//! A very small HTTP layer: request and response values plus helpers. No web framework.

use std::collections::HashMap;

use bytes::Bytes;
use hyper::header::{HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, StatusCode};
use serde::Serialize;

pub struct Req {
    pub method: Method,
    pub path: String,
    pub query: HashMap<String, String>,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl Req {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    pub fn is_safe_method(&self) -> bool {
        self.method == Method::GET || self.method == Method::HEAD
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        self.header("cookie")?.split(';').filter_map(|p| p.trim().split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| v.to_string())
    }
}

pub struct Resp {
    pub status: StatusCode,
    pub headers: Vec<(HeaderName, HeaderValue)>,
    pub body: Bytes,
}

impl Resp {
    pub fn bytes(status: StatusCode, content_type: &str, body: Bytes) -> Resp {
        let mut r = Resp { status, headers: Vec::new(), body };
        r.set("content-type", content_type);
        r
    }

    pub fn json<T: Serialize>(status: StatusCode, value: &T) -> Resp {
        match serde_json::to_vec(value) {
            Ok(bytes) => Resp::bytes(status, "application/json", Bytes::from(bytes)),
            Err(_) => Resp::bytes(
                StatusCode::INTERNAL_SERVER_ERROR,
                "application/problem+json",
                Bytes::from_static(
                    br#"{"type":"about:blank","title":"Something went wrong on the server.","status":500,"code":"internal","request_id":"","errors":[]}"#,
                ),
            ),
        }
    }

    pub fn ok<T: Serialize>(value: &T) -> Resp {
        Resp::json(StatusCode::OK, value)
    }

    pub fn no_content() -> Resp {
        Resp { status: StatusCode::NO_CONTENT, headers: Vec::new(), body: Bytes::new() }
    }

    pub fn text(status: StatusCode, content_type: &str, text: String) -> Resp {
        Resp::bytes(status, content_type, Bytes::from(text))
    }

    pub fn set(&mut self, name: &'static str, value: &str) {
        if let Ok(v) = HeaderValue::from_str(value) {
            self.headers.retain(|(n, _)| n.as_str() != name);
            self.headers.push((HeaderName::from_static(name), v));
        }
    }

    pub fn with(mut self, name: &'static str, value: &str) -> Resp {
        self.set(name, value);
        self
    }
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Decode `%XX` escapes (and `+` as space when `plus_is_space`). Invalid UTF-8 returns `None`.
pub fn percent_decode(text: &str, plus_is_space: bool) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let h = hex(*bytes.get(i + 1)?)?;
                let l = hex(*bytes.get(i + 2)?)?;
                out.push(h * 16 + l);
                i += 3;
            }
            b'+' if plus_is_space => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

pub fn parse_query(raw: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in raw.unwrap_or("").split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if let (Some(k), Some(v)) = (percent_decode(k, true), percent_decode(v, true)) {
            map.insert(k, v);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_percent_and_plus() {
        assert_eq!(percent_decode("a%20b+c", true).unwrap(), "a b c");
        assert_eq!(percent_decode("a%20b+c", false).unwrap(), "a b+c");
        assert!(percent_decode("%zz", true).is_none());
        assert!(percent_decode("%ff", true).is_none());
        assert!(percent_decode("%4", true).is_none());
    }

    #[test]
    fn parses_query_strings() {
        let q = parse_query(Some("mode=replace&flag&x=a%26b"));
        assert_eq!((q["mode"].as_str(), q["flag"].as_str(), q["x"].as_str()), ("replace", "", "a&b"));
        assert!(parse_query(None).is_empty());
    }

    #[test]
    fn cookies_are_found_by_exact_name() {
        let mut headers = HeaderMap::new();
        headers.insert("cookie", HeaderValue::from_static("a=1; ibadah_session=tok; b=2"));
        let r = Req { method: Method::GET, path: "/".into(), query: HashMap::new(), headers, body: Bytes::new() };
        assert_eq!(r.cookie("ibadah_session").as_deref(), Some("tok"));
        assert_eq!(r.cookie("session"), None);
    }
}
