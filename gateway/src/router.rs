//! The static route table. Every route must declare how it is protected: a `Decl` has no defaults,
//! so a route without all declarations does not compile.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use backend::ServiceError;
use hyper::Method;

use crate::ctx::Ctx;
use crate::http::Resp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auth {
    /// Anybody.
    None,
    /// A signed-in session whose second step (if any) is done.
    Session,
    /// A session that may still be waiting for its second step (verify, sign out).
    Pending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Csrf {
    None,
    /// Before sign-in: the token in the header must equal the one in the CSRF cookie.
    DoubleSubmit,
    /// Signed in: the token in the header must equal the session's token.
    Session,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RateClass {
    Auth,
    Read,
    Write,
    Heavy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyLimit {
    None,
    Json,
    Upload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timeout {
    Fast,
    Slow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CachePolicy {
    NoStore,
}

#[derive(Clone, Copy, Debug)]
pub struct Decl {
    pub auth: Auth,
    pub csrf: Csrf,
    pub permission: Option<&'static str>,
    pub body: BodyLimit,
    pub timeout: Timeout,
    pub rate: RateClass,
    pub cache: CachePolicy,
}

pub enum Fail {
    Service(ServiceError),
    BadRequest(String),
}

impl From<ServiceError> for Fail {
    fn from(e: ServiceError) -> Self {
        Fail::Service(e)
    }
}

pub type HResult = Result<Resp, Fail>;
pub type Handler = Box<dyn Fn(Ctx) -> Pin<Box<dyn Future<Output = HResult> + Send>> + Send + Sync>;

pub fn handler<F, Fut>(f: F) -> Handler
where
    F: Fn(Ctx) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = HResult> + Send + 'static,
{
    Box::new(move |ctx| Box::pin(f(ctx)))
}

enum Seg {
    Lit(&'static str),
    Param(&'static str),
}

pub struct Route {
    pub method: Method,
    pub pattern: &'static str,
    segments: Vec<Seg>,
    pub decl: Decl,
    pub handler: Handler,
}

#[derive(Default)]
pub struct Router {
    routes: Vec<Route>,
}

pub enum Found<'a> {
    Hit(&'a Route, HashMap<String, String>),
    WrongMethod,
    Missing,
}

fn split(path: &str) -> Vec<&str> {
    path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect()
}

impl Router {
    pub fn add(&mut self, method: Method, pattern: &'static str, decl: Decl, handler: Handler) {
        let segments = split(pattern)
            .into_iter()
            .map(|s| match s.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
                Some(name) => Seg::Param(name),
                None => Seg::Lit(s),
            })
            .collect();
        self.routes.push(Route { method, pattern, segments, decl, handler });
    }

    #[cfg(test)]
    pub fn routes(&self) -> &[Route] {
        &self.routes
    }

    pub fn find(&self, method: &Method, path: &str) -> Found<'_> {
        let parts = split(path);
        let mut path_matched = false;
        for r in &self.routes {
            if r.segments.len() != parts.len() {
                continue;
            }
            let mut params = HashMap::new();
            let ok = r.segments.iter().zip(&parts).all(|(seg, part)| match seg {
                Seg::Lit(l) => l == part,
                Seg::Param(name) => {
                    params.insert((*name).to_string(), (*part).to_string());
                    true
                }
            });
            if ok {
                path_matched = true;
                if r.method == *method {
                    return Found::Hit(r, params);
                }
            }
        }
        if path_matched {
            Found::WrongMethod
        } else {
            Found::Missing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl() -> Decl {
        Decl {
            auth: Auth::None,
            csrf: Csrf::None,
            permission: None,
            body: BodyLimit::None,
            timeout: Timeout::Fast,
            rate: RateClass::Read,
            cache: CachePolicy::NoStore,
        }
    }

    #[test]
    fn matching_params_methods_and_unknown_paths() {
        let mut r = Router::default();
        r.add(Method::GET, "/api/v1/prayer-records/{id}", decl(), handler(|_| async { Ok(Resp::no_content()) }));
        r.add(Method::PATCH, "/api/v1/prayer-records/{id}", decl(), handler(|_| async { Ok(Resp::no_content()) }));
        match r.find(&Method::GET, "/api/v1/prayer-records/42") {
            Found::Hit(route, p) => assert_eq!((route.method.as_str(), p["id"].as_str()), ("GET", "42")),
            _ => panic!("should match"),
        }
        assert!(matches!(r.find(&Method::DELETE, "/api/v1/prayer-records/42"), Found::WrongMethod));
        assert!(matches!(r.find(&Method::GET, "/api/v1/nothing"), Found::Missing));
        assert!(matches!(r.find(&Method::GET, "/api/v1/prayer-records/1/extra"), Found::Missing));
        assert!(matches!(r.find(&Method::GET, "/api/v1/prayer-records/7/"), Found::Hit(..)), "trailing slash is tolerated");
    }
}
