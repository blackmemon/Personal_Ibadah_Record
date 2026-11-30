//! The only HTTP entry point. Transport only: routing, sessions, CSRF, rate limits, problem+json.
//! Business rules live in `backend/`.

mod ctx;
mod handlers;
mod http;
mod problem;
mod rate;
mod router;
mod routes;
mod security;
mod static_files;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use auth::sessions;
use backend::App;
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::service::service_fn;
use hyper::{Method, Request, Response};
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::ctx::Ctx;
use crate::http::{Req, Resp};
use crate::router::{Auth, BodyLimit, Csrf, Fail, Found, Timeout};

pub struct State {
    pub app: Arc<App>,
    router: router::Router,
    pub limiter: rate::Limiter,
}

pub struct RunningServer {
    pub addr: SocketAddr,
    pub state: Arc<State>,
    shutdown: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
    worker: Option<JoinHandle<()>>,
}

impl RunningServer {
    pub async fn stop(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        let _ = self.task.await;
        if let Some(w) = self.worker.take() {
            w.abort();
        }
    }
}

fn request_id() -> String {
    format!("r-{}", &auth::new_session_token()[..12])
}

fn finish(mut resp: Resp, state: &State, id: &str, no_store: bool) -> Response<Full<Bytes>> {
    security::apply_headers(&mut resp, state.app.settings.secure_cookies, no_store);
    resp.set("x-request-id", id);
    let mut builder = Response::builder().status(resp.status);
    for (name, value) in resp.headers {
        builder = builder.header(name, value);
    }
    builder.body(Full::new(resp.body)).unwrap_or_else(|_| Response::new(Full::new(Bytes::new())))
}

async fn read_body(body: Incoming, limit: usize) -> Result<Bytes, ()> {
    Limited::new(body, limit).collect().await.map(|c| c.to_bytes()).map_err(|_| ())
}

async fn session_from(state: &State, req: &Req) -> Option<sessions::Session> {
    let token = req.cookie(state.app.settings.cookie_name())?;
    let conn = state.app.db.conn().await.ok()?;
    sessions::authenticate(&conn, &state.app.settings, &state.app.clock, &token).await.ok()
}

async fn handle(state: Arc<State>, peer: SocketAddr, request: Request<Incoming>) -> Result<Response<Full<Bytes>>, Infallible> {
    let id = request_id();
    let (parts, body) = request.into_parts();
    let path = parts.uri.path().to_string();
    let ip = peer.ip().to_string();
    let settings = &state.app.settings;
    let mut req = Req { method: parts.method, path: path.clone(), query: http::parse_query(parts.uri.query()), headers: parts.headers, body: Bytes::new() };

    // ---- everything that is not the API: the generated loader and the WASM bundles ----
    if !path.starts_with("/api/") && !path.starts_with("/health/") {
        let no_store = false;
        if req.method != Method::GET && req.method != Method::HEAD {
            return Ok(finish(problem::method_not_allowed(&id), &state, &id, true));
        }
        let resp = serve_static(&state, &req, &id).await;
        return Ok(finish(resp, &state, &id, no_store));
    }

    // ---- 1. route lookup (so the body limit is known before the body is read) ----
    let (route, params) = match state.router.find(&req.method, &path) {
        Found::Hit(r, p) => (r, p),
        Found::WrongMethod => return Ok(finish(problem::method_not_allowed(&id), &state, &id, true)),
        Found::Missing => return Ok(finish(problem::not_found(&id), &state, &id, true)),
    };
    let decl = route.decl;

    // ---- 2. rate limit by route class ----
    if let Err(wait) = state.limiter.check(&ip, decl.rate) {
        return Ok(finish(problem::rate_limited(&id, wait), &state, &id, true));
    }

    // ---- 3. body size limit ----
    let limit = match decl.body {
        BodyLimit::None => 0,
        BodyLimit::Json => settings.max_json_bytes,
        BodyLimit::Upload => settings.max_body_bytes,
    };
    match read_body(body, limit.max(1)).await {
        Ok(b) => req.body = b,
        Err(()) => return Ok(finish(problem::too_large(&id), &state, &id, true)),
    }

    // ---- 4. cross-site check for state-changing requests ----
    let changes = !req.is_safe_method();
    if changes && !security::same_origin(&req) {
        return Ok(finish(problem::csrf_failed(&id), &state, &id, true));
    }

    // ---- 5. session ----
    let old_token = req.cookie(settings.cookie_name());
    let session = if decl.auth == Auth::None { None } else { session_from(&state, &req).await };
    if decl.auth != Auth::None {
        match &session {
            None => return Ok(finish(problem::not_authenticated(&id), &state, &id, true)),
            Some(s) if s.mfa_pending && decl.auth == Auth::Session => {
                return Ok(finish(
                    problem::problem(hyper::StatusCode::UNAUTHORIZED, shared::errors::code::MFA_REQUIRED, "A second step is needed.", &id, vec![]),
                    &state,
                    &id,
                    true,
                ))
            }
            _ => {}
        }
    }

    // ---- 6. CSRF ----
    if changes {
        let header = req.header("x-csrf-token").unwrap_or("");
        let ok = match decl.csrf {
            Csrf::None => true,
            Csrf::DoubleSubmit => req.cookie(auth::CSRF_COOKIE).is_some_and(|c| auth::same_token(&c, header)),
            Csrf::Session => session.as_ref().is_some_and(|s| auth::same_token(&s.csrf_token, header)),
        };
        if !ok {
            return Ok(finish(problem::csrf_failed(&id), &state, &id, true));
        }
    }

    // ---- 7. actor and permission (the service checks again) ----
    let actor = session.as_ref().map(|s| backend::services::account::actor_of(s, &id, Some(ip.clone())));
    if let (Some(p), Some(a)) = (decl.permission, &actor) {
        if !a.can(p) {
            backend::audit::log(&state.app, Some(a), "permission_denied", "denied", None, &format!("{} {}", req.method, path)).await;
            return Ok(finish(problem::from_service(&backend::ServiceError::Forbidden, &id), &state, &id, true));
        }
    }

    // ---- 8. handler with a timeout ----
    tracing::debug!(request_id = %id, route = route.pattern, "handling");
    let ctx = Ctx { app: state.app.clone(), req, params, session, actor, ip: Some(ip), old_token };
    let secs = match decl.timeout {
        Timeout::Fast => settings.request_timeout_secs.min(15),
        Timeout::Slow => settings.request_timeout_secs.max(30),
    };
    let result = tokio::time::timeout(Duration::from_secs(secs), (route.handler)(ctx)).await;
    let resp = match result {
        Err(_) => problem::timed_out(&id),
        Ok(Ok(r)) => r,
        Ok(Err(Fail::Service(e))) => problem::from_service(&e, &id),
        Ok(Err(Fail::BadRequest(m))) => problem::bad_request(&id, &m),
    };
    Ok(finish(resp, &state, &id, decl.cache == router::CachePolicy::NoStore))
}

/// Loader page and assets. The signed-in bundle is only handed to signed-in people.
async fn serve_static(state: &State, req: &Req, id: &str) -> Resp {
    let settings = &state.app.settings;
    let path = req.path.as_str();
    if let Some(rest) = path.strip_prefix("/assets/public/") {
        return match static_files::resolve(&settings.public_dir().join("assets"), rest) {
            Some(p) => static_files::serve_file(req, p, static_files::Kind::Asset { protected: false }, id).await,
            None => problem::not_found(id),
        };
    }
    let signed_in = session_from(state, req).await.is_some_and(|s| !s.mfa_pending);
    if let Some(rest) = path.strip_prefix("/assets/protected/") {
        if !signed_in {
            return problem::not_authenticated(id);
        }
        return match static_files::resolve(&settings.protected_dir().join("assets"), rest) {
            Some(p) => static_files::serve_file(req, p, static_files::Kind::Asset { protected: true }, id).await,
            None => problem::not_found(id),
        };
    }
    // a page route: no file extension. Anything with an extension that is not an asset does not exist.
    if path.rsplit('/').next().is_some_and(|last| last.contains('.')) {
        return problem::not_found(id);
    }
    let dir = if signed_in { settings.protected_dir() } else { settings.public_dir() };
    static_files::serve_file(req, dir.join("index.html"), static_files::Kind::Loader, id).await
}

/// Start listening. Use port 0 in the settings to get a free port (tests do this).
pub async fn start(app: Arc<App>) -> Result<RunningServer, String> {
    let bind = app.settings.bind;
    let embedded = app.settings.embedded_worker;
    let state = Arc::new(State { app: app.clone(), router: routes::build(), limiter: rate::Limiter::default() });
    let listener = TcpListener::bind(bind).await.map_err(|e| format!("cannot listen on {bind}: {e}"))?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let (tx, mut rx) = oneshot::channel::<()>();

    let worker = embedded.then(|| {
        let app = app.clone();
        tokio::spawn(async move {
            let mut last_tick = std::time::Instant::now() - Duration::from_secs(3600);
            loop {
                if let Err(e) = backend::jobs::run_pending(&app).await {
                    tracing::error!("job runner: {e}");
                }
                if last_tick.elapsed() >= Duration::from_secs(60) {
                    if let Err(e) = backend::jobs::tick(&app).await {
                        tracing::error!("housekeeping: {e}");
                    }
                    last_tick = std::time::Instant::now();
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        })
    });

    let st = state.clone();
    let task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut rx => break,
                accepted = listener.accept() => {
                    let Ok((stream, peer)) = accepted else { continue };
                    let state = st.clone();
                    tokio::spawn(async move {
                        let service = service_fn(move |req| handle(state.clone(), peer, req));
                        let conn = hyper::server::conn::http1::Builder::new()
                            .timer(TokioTimer::new())
                            .header_read_timeout(Duration::from_secs(10))
                            .serve_connection(TokioIo::new(stream), service);
                        if let Err(e) = conn.await {
                            tracing::debug!("connection ended: {e}");
                        }
                    });
                }
            }
        }
    });
    Ok(RunningServer { addr, state, shutdown: Some(tx), task, worker })
}

/// Run until Ctrl+C.
pub async fn run(app: Arc<App>) -> Result<(), String> {
    let server = start(app).await?;
    tracing::info!("Personal Ibadah Record is running at http://{}", server.addr);
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down");
    server.stop().await;
    Ok(())
}
