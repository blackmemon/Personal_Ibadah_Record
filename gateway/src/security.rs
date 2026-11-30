//! Security headers and cross-site request checks.

use crate::http::{Req, Resp};

/// Strict CSP for the generated loader and the WASM runtime. No inline script, no external hosts.
/// `style-src-attr` is needed because the canvas size is set through a style attribute.
pub const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self'; \
style-src-attr 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; \
base-uri 'none'; frame-ancestors 'none'; form-action 'self'";

pub fn apply_headers(resp: &mut Resp, secure: bool, no_store: bool) {
    resp.set("content-security-policy", CSP);
    resp.set("x-content-type-options", "nosniff");
    resp.set("referrer-policy", "no-referrer");
    resp.set("x-frame-options", "DENY");
    resp.set("cross-origin-opener-policy", "same-origin");
    resp.set("cross-origin-resource-policy", "same-origin");
    resp.set("permissions-policy", "camera=(), microphone=(), geolocation=()");
    if secure {
        resp.set("strict-transport-security", "max-age=63072000; includeSubDomains");
    }
    if no_store {
        resp.set("cache-control", "no-store");
    }
}

/// A state-changing request that a browser says came from another site is refused.
/// Browsers always send `Origin` on cross-site POST, PATCH and DELETE.
pub fn same_origin(req: &Req) -> bool {
    let Some(origin) = req.header("origin") else { return true };
    let host = req.header("host").unwrap_or("");
    let origin_host = origin.split_once("://").map(|(_, rest)| rest).unwrap_or(origin).trim_end_matches('/');
    !host.is_empty() && origin_host.eq_ignore_ascii_case(host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use hyper::header::{HeaderMap, HeaderValue};
    use hyper::Method;
    use std::collections::HashMap;

    fn req(headers: &[(&'static str, &'static str)]) -> Req {
        let mut h = HeaderMap::new();
        for (k, v) in headers {
            h.insert(*k, HeaderValue::from_static(v));
        }
        Req { method: Method::POST, path: "/".into(), query: HashMap::new(), headers: h, body: Bytes::new() }
    }

    #[test]
    fn origin_rules() {
        assert!(same_origin(&req(&[("host", "x.test")])), "no Origin header: not a cross-site browser request");
        assert!(same_origin(&req(&[("host", "x.test"), ("origin", "http://x.test")])));
        assert!(!same_origin(&req(&[("host", "x.test"), ("origin", "http://evil.test")])));
        assert!(!same_origin(&req(&[("origin", "http://x.test")])));
    }

    #[test]
    fn csp_has_no_unsafe_script_and_no_remote_hosts() {
        assert!(!CSP.contains("script-src 'self' 'unsafe-inline'") && !CSP.contains("http"));
        assert!(CSP.contains("'wasm-unsafe-eval'") && CSP.contains("frame-ancestors 'none'"));
    }
}
