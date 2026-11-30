//! The complete route table. Each line states how the route is protected (see `router::Decl`).

use hyper::Method;
use shared::modules::users::perm;

use crate::handlers::{auth, backups, health, io, jobs, me, query, records, users};
use crate::router::{handler, Auth, BodyLimit, CachePolicy, Csrf, Decl, RateClass, Router, Timeout};

const fn decl(auth: Auth, csrf: Csrf, permission: Option<&'static str>, body: BodyLimit, timeout: Timeout, rate: RateClass) -> Decl {
    Decl { auth, csrf, permission, body, timeout, rate, cache: CachePolicy::NoStore }
}

/// Anybody, no body (health, csrf).
const OPEN_GET: Decl = decl(Auth::None, Csrf::None, None, BodyLimit::None, Timeout::Fast, RateClass::Read);
/// Before sign-in: JSON body, double-submit CSRF.
const PRE_LOGIN: Decl = decl(Auth::None, Csrf::DoubleSubmit, None, BodyLimit::Json, Timeout::Slow, RateClass::Auth);

fn read(permission: Option<&'static str>) -> Decl {
    decl(Auth::Session, Csrf::None, permission, BodyLimit::None, Timeout::Fast, RateClass::Read)
}

fn write(permission: Option<&'static str>) -> Decl {
    decl(Auth::Session, Csrf::Session, permission, BodyLimit::Json, Timeout::Fast, RateClass::Write)
}

fn slow_read(permission: Option<&'static str>) -> Decl {
    decl(Auth::Session, Csrf::None, permission, BodyLimit::None, Timeout::Slow, RateClass::Read)
}

fn slow_write(permission: Option<&'static str>, body: BodyLimit, rate: RateClass) -> Decl {
    decl(Auth::Session, Csrf::Session, permission, body, Timeout::Slow, rate)
}

pub fn build() -> Router {
    let mut r = Router::default();
    let v1 = |p: &str| -> &'static str { Box::leak(format!("/api/v1{p}").into_boxed_str()) };

    // health (not under /api)
    r.add(Method::GET, "/health/live", OPEN_GET, handler(health::live));
    r.add(Method::GET, "/health/ready", OPEN_GET, handler(health::ready));

    // pre-login and session
    r.add(Method::GET, v1("/auth/csrf"), decl(Auth::None, Csrf::None, None, BodyLimit::None, Timeout::Fast, RateClass::Auth), handler(auth::csrf));
    r.add(Method::POST, v1("/auth/setup"), PRE_LOGIN, handler(auth::setup));
    r.add(Method::POST, v1("/auth/login"), PRE_LOGIN, handler(auth::login));
    r.add(
        Method::POST,
        v1("/auth/mfa/verify"),
        decl(Auth::Pending, Csrf::Session, None, BodyLimit::Json, Timeout::Slow, RateClass::Auth),
        handler(auth::mfa_verify),
    );
    r.add(Method::POST, v1("/auth/logout"), decl(Auth::Pending, Csrf::Session, None, BodyLimit::None, Timeout::Fast, RateClass::Write), handler(auth::logout));
    r.add(Method::GET, v1("/session"), read(None), handler(auth::session));
    r.add(
        Method::POST,
        v1("/session/refresh-activity"),
        decl(Auth::Session, Csrf::Session, None, BodyLimit::None, Timeout::Fast, RateClass::Write),
        handler(auth::session),
    );

    // me
    r.add(Method::GET, v1("/me"), read(None), handler(me::get));
    r.add(Method::POST, v1("/me/password"), decl(Auth::Session, Csrf::Session, None, BodyLimit::Json, Timeout::Slow, RateClass::Auth), handler(me::password));
    r.add(Method::POST, v1("/me/mfa/totp"), decl(Auth::Session, Csrf::Session, None, BodyLimit::None, Timeout::Fast, RateClass::Auth), handler(me::totp_start));
    r.add(
        Method::POST,
        v1("/me/mfa/totp/confirm"),
        decl(Auth::Session, Csrf::Session, None, BodyLimit::Json, Timeout::Fast, RateClass::Auth),
        handler(me::totp_confirm),
    );
    r.add(
        Method::POST,
        v1("/me/mfa/totp/disable"),
        decl(Auth::Session, Csrf::Session, None, BodyLimit::Json, Timeout::Slow, RateClass::Auth),
        handler(me::totp_disable),
    );
    r.add(
        Method::POST,
        v1("/me/recovery-codes"),
        decl(Auth::Session, Csrf::Session, None, BodyLimit::None, Timeout::Fast, RateClass::Auth),
        handler(me::recovery_codes),
    );
    r.add(Method::POST, v1("/me/data/clear"), write(Some(perm::RECORDS)), handler(me::clear_data));

    // people and roles (administrators)
    r.add(
        Method::POST,
        v1("/users"),
        decl(Auth::Session, Csrf::Session, Some(perm::USERS), BodyLimit::Json, Timeout::Slow, RateClass::Write),
        handler(users::create),
    );
    r.add(Method::GET, v1("/users/{id}"), read(Some(perm::USERS)), handler(users::get));
    r.add(
        Method::PATCH,
        v1("/users/{id}"),
        decl(Auth::Session, Csrf::Session, Some(perm::USERS), BodyLimit::Json, Timeout::Slow, RateClass::Write),
        handler(users::patch),
    );
    r.add(Method::POST, v1("/users/{id}/erase"), write(Some(perm::USERS)), handler(users::erase));
    r.add(Method::GET, v1("/roles"), read(Some(perm::USERS)), handler(users::roles));
    r.add(Method::GET, v1("/security"), read(Some(perm::USERS)), handler(users::security));

    // records and settings
    r.add(Method::POST, v1("/prayer-records"), write(Some(perm::RECORDS)), handler(records::prayer_create));
    r.add(Method::GET, v1("/prayer-records/{id}"), read(Some(perm::RECORDS)), handler(records::prayer_get));
    r.add(Method::PATCH, v1("/prayer-records/{id}"), write(Some(perm::RECORDS)), handler(records::prayer_patch));
    r.add(Method::DELETE, v1("/prayer-records/{id}"), write(Some(perm::RECORDS)), handler(records::prayer_delete));
    r.add(Method::POST, v1("/sadaqah-records"), write(Some(perm::RECORDS)), handler(records::sadaqah_create));
    r.add(Method::GET, v1("/sadaqah-records/{id}"), read(Some(perm::RECORDS)), handler(records::sadaqah_get));
    r.add(Method::PATCH, v1("/sadaqah-records/{id}"), write(Some(perm::RECORDS)), handler(records::sadaqah_patch));
    r.add(Method::DELETE, v1("/sadaqah-records/{id}"), write(Some(perm::RECORDS)), handler(records::sadaqah_delete));
    r.add(Method::GET, v1("/settings"), read(Some(perm::SETTINGS)), handler(records::settings_get));
    r.add(Method::PATCH, v1("/settings"), write(Some(perm::SETTINGS)), handler(records::settings_patch));

    // Universal Data Query Engine (the service checks the module's own permission)
    r.add(Method::GET, v1("/query/{module}/schema"), read(None), handler(query::schema));
    r.add(Method::POST, v1("/query/{module}"), slow_write(None, BodyLimit::Json, RateClass::Read), handler(query::execute));
    r.add(Method::POST, v1("/query/{module}/metrics"), slow_write(None, BodyLimit::Json, RateClass::Read), handler(query::metrics));
    r.add(Method::GET, v1("/saved-queries"), read(None), handler(query::saved_list));
    r.add(Method::POST, v1("/saved-queries"), write(None), handler(query::saved_create));
    r.add(Method::DELETE, v1("/saved-queries/{id}"), write(None), handler(query::saved_delete));

    // import and export
    r.add(Method::GET, v1("/imports/{module}/template"), read(Some(perm::DATA_IO)), handler(io::template));
    r.add(Method::POST, v1("/imports/{module}"), slow_write(Some(perm::DATA_IO), BodyLimit::Upload, RateClass::Heavy), handler(io::import));
    r.add(Method::POST, v1("/exports/{module}"), slow_write(None, BodyLimit::Json, RateClass::Heavy), handler(io::export));
    r.add(Method::GET, v1("/reports/summary.csv"), slow_read(Some(perm::RECORDS)), handler(io::summary));

    // jobs
    r.add(Method::GET, v1("/jobs/{id}"), read(None), handler(jobs::get));
    r.add(Method::GET, v1("/jobs/{id}/result"), read(None), handler(jobs::result));
    r.add(
        Method::POST,
        v1("/jobs/{id}/cancel"),
        decl(Auth::Session, Csrf::Session, None, BodyLimit::None, Timeout::Fast, RateClass::Write),
        handler(jobs::cancel),
    );

    // backups (administrators)
    r.add(Method::GET, v1("/backups"), read(Some(perm::BACKUP)), handler(backups::list));
    r.add(Method::POST, v1("/backups"), slow_write(Some(perm::BACKUP), BodyLimit::None, RateClass::Heavy), handler(backups::create));
    r.add(Method::GET, v1("/backups/{name}/download"), slow_read(Some(perm::BACKUP)), handler(backups::download));
    r.add(Method::POST, v1("/backups/{name}/restore"), slow_write(Some(perm::BACKUP), BodyLimit::Json, RateClass::Heavy), handler(backups::restore));
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::Method;

    #[test]
    fn every_state_changing_signed_in_route_requires_csrf_and_every_route_is_rate_limited() {
        let router = build();
        assert!(router.routes().len() > 40);
        for route in router.routes() {
            let changes = route.method != Method::GET && route.method != Method::HEAD;
            if changes && route.decl.auth != Auth::None {
                assert_eq!(route.decl.csrf, Csrf::Session, "{} {}", route.method, route.pattern);
            }
            if changes && route.decl.auth == Auth::None {
                assert_eq!(route.decl.csrf, Csrf::DoubleSubmit, "{} {}", route.method, route.pattern);
            }
            if route.decl.auth != Auth::None && route.pattern.starts_with("/api/v1/") {
                assert!(route.pattern != "/api/v1/auth/csrf");
            }
        }
    }

    #[test]
    fn administrator_routes_declare_their_permission() {
        let router = build();
        for route in router.routes() {
            for admin_path in ["/users", "/roles", "/backups", "/security"] {
                if route.pattern.starts_with(&format!("/api/v1{admin_path}")) {
                    assert!(route.decl.permission.is_some(), "{}", route.pattern);
                }
            }
        }
    }
}
