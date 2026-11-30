//! Set-up, sign-in (with the optional second step), sign-out, password, two-step verification.

use auth::sessions::{self, Session};
use auth::{credentials, hash_password, verify_password, Actor};
use chrono::Duration;
use shared::auth::{LoginOutcome, LoginRequest, MeView, MfaVerify, PasswordChange, RecoveryCodes, SetupRequest, TotpConfirm, TotpDisable, TotpEnrolment};
use shared::ids::UserId;
use shared::modules::users::{permissions_for, Role, UserView};
use shared::session::SessionInfo;
use shared::time::to_rfc3339;

use crate::audit;
use crate::core::{App, ServiceError, ServiceResult};
use crate::domain::validation::{validate_password, validate_username};

/// A freshly created session and the cookie token that goes with it.
pub struct Started {
    pub info: SessionInfo,
    pub token: String,
}

pub fn session_info(app: &App, s: &Session) -> SessionInfo {
    SessionInfo {
        user: s.user.clone(),
        csrf_token: s.csrf_token.clone(),
        permissions: permissions_for(s.user.role).into_iter().map(String::from).collect(),
        idle_timeout_secs: app.settings.idle_timeout_secs,
        idle_expires_at: s.idle_expires_at.clone(),
        hard_expires_at: s.hard_expires_at.clone(),
    }
}

pub fn actor_of(s: &Session, request_id: &str, ip: Option<String>) -> Actor {
    Actor { user_id: UserId(s.user.id), username: s.user.username.clone(), role: s.user.role, session_id: s.id, request_id: request_id.to_string(), ip }
}

/// Is the very first account still to be created?
pub async fn needs_setup(app: &App) -> ServiceResult<bool> {
    let conn = app.db.conn().await?;
    Ok(credentials::count(&conn).await? == 0)
}

async fn start(app: &App, user: &UserView, mfa_pending: bool, replace_token: Option<&str>) -> ServiceResult<Started> {
    let conn = app.db.conn().await?;
    if let Some(old) = replace_token {
        // session rotation: whatever session this browser held before dies now
        sessions::revoke_token(&conn, old).await?;
    }
    let (token, csrf, hard) = sessions::create(&conn, &app.settings, &app.clock, user.id, mfa_pending).await?;
    let idle = app.clock.now() + Duration::seconds(app.settings.idle_timeout_secs as i64);
    Ok(Started {
        token,
        info: SessionInfo {
            user: user.clone(),
            csrf_token: csrf,
            permissions: permissions_for(user.role).into_iter().map(String::from).collect(),
            idle_timeout_secs: app.settings.idle_timeout_secs,
            idle_expires_at: to_rfc3339(idle),
            hard_expires_at: hard,
        },
    })
}

/// First-run set-up. Only works while there are no users; the first account becomes the administrator.
pub async fn setup(app: &App, req: SetupRequest, ip: Option<&str>) -> ServiceResult<Started> {
    let username = validate_username(&req.username)?;
    validate_password(&req.password)?;
    let hash = hash_password(req.password).await?;
    let conn = app.db.conn().await?;
    let id = credentials::create_first_admin(&conn, &username, &hash, &app.clock.now_text())
        .await?
        .ok_or_else(|| ServiceError::conflict("Set-up is already complete. Ask an administrator for an account."))?;
    let user = credentials::find_by_id(&conn, id).await?.ok_or_else(|| ServiceError::Internal("new admin missing".into()))?.view;
    audit::log_anonymous(app, Some(&username), ip, "setup", "ok", "first administrator created").await;
    start(app, &user, false, None).await
}

fn clean_for_log(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(40).collect()
}

/// Two levels of lock-out: 5 failures in 15 minutes, or 15 failures in 24 hours.
async fn check_lockout(app: &App, username: &str) -> ServiceResult<()> {
    let conn = app.db.conn().await?;
    let now = app.clock.now();
    credentials::purge_old_attempts(&conn, &to_rfc3339(now - Duration::hours(24))).await?;
    let short = credentials::failed_logins_since(&conn, username, &to_rfc3339(now - Duration::seconds(app.settings.lockout_secs as i64))).await?;
    let long = credentials::failed_logins_since(&conn, username, &to_rfc3339(now - Duration::hours(24))).await?;
    if short >= app.settings.max_login_failures as i64 || long >= app.settings.max_login_failures as i64 * 3 {
        return Err(ServiceError::RateLimited);
    }
    Ok(())
}

pub async fn login(app: &App, req: LoginRequest, ip: Option<&str>, old_token: Option<&str>) -> ServiceResult<(LoginOutcome, Started)> {
    let username = req.username.trim().to_lowercase();
    check_lockout(app, &username).await?;
    let conn = app.db.conn().await?;
    let found = credentials::find_by_name(&conn, &username).await?;
    // Always verify something so the response time does not reveal whether the name exists.
    let ok = match &found {
        Some(row) if row.view.active => verify_password(req.password.clone(), row.password_hash.clone()).await,
        _ => {
            verify_password(req.password.clone(), app.dummy_hash.clone()).await;
            false
        }
    };
    let Some(row) = found.filter(|_| ok) else {
        credentials::record_failed_login(&conn, &username, &app.clock.now_text()).await?;
        audit::log_anonymous(app, Some(&clean_for_log(&username)), ip, "login_failed", "failed", "").await;
        return Err(ServiceError::BadCredentials);
    };
    credentials::clear_failed_logins(&conn, &username).await?;
    let mfa = row.view.mfa_enabled;
    if !mfa {
        credentials::touch_login(&conn, row.view.id, &app.clock.now_text()).await?;
    }
    sessions::purge_dead(&conn, &app.clock.now_text()).await?;
    let mut user = row.view;
    if !mfa {
        user.last_login_at = Some(app.clock.now_text());
    }
    let started = start(app, &user, mfa, old_token).await?;
    if mfa {
        audit::log_anonymous(app, Some(&user.username), ip, "login_password_ok", "ok", "second step pending").await;
        let outcome = LoginOutcome::MfaRequired { csrf_token: started.info.csrf_token.clone() };
        Ok((outcome, started))
    } else {
        audit::log_anonymous(app, Some(&user.username), ip, "login", "ok", "").await;
        let outcome = LoginOutcome::Done { session: started.info.clone() };
        Ok((outcome, started))
    }
}

/// Second step: an authenticator code or a one-time recovery code. Counts as a failed sign-in when wrong.
pub async fn mfa_verify(app: &App, session: &Session, req: MfaVerify, ip: Option<&str>) -> ServiceResult<SessionInfo> {
    if !session.mfa_pending {
        return Err(ServiceError::conflict("This session does not need a second step."));
    }
    let username = session.user.username.to_lowercase();
    check_lockout(app, &username).await?;
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, session.user.id).await?.ok_or(ServiceError::Unauthenticated)?;
    let secret = row.totp_secret.clone().ok_or(ServiceError::Unauthenticated)?;
    let by_app = auth::check_totp(&secret, &row.view.username, &req.code)?;
    let by_recovery = !by_app && credentials::use_recovery_code(&conn, row.view.id, &auth::hash_recovery_code(&req.code), &app.clock.now_text()).await?;
    if !by_app && !by_recovery {
        credentials::record_failed_login(&conn, &username, &app.clock.now_text()).await?;
        audit::log_anonymous(app, Some(&username), ip, "mfa_failed", "failed", "").await;
        return Err(ServiceError::validation("code", "That code is not correct."));
    }
    sessions::clear_mfa_pending(&conn, session.id).await?;
    credentials::touch_login(&conn, row.view.id, &app.clock.now_text()).await?;
    credentials::clear_failed_logins(&conn, &username).await?;
    audit::log_anonymous(app, Some(&username), ip, if by_recovery { "mfa_recovery_used" } else { "login" }, "ok", "").await;
    let mut s = session.clone();
    s.mfa_pending = false;
    Ok(session_info(app, &s))
}

pub async fn logout(app: &App, actor: &Actor) -> ServiceResult<()> {
    let conn = app.db.conn().await?;
    sessions::revoke(&conn, actor.session_id).await?;
    audit::log(app, Some(actor), "logout", "ok", None, "").await;
    Ok(())
}

/// Sign out a session that never completed its second step.
pub async fn abandon(app: &App, session: &Session) -> ServiceResult<()> {
    let conn = app.db.conn().await?;
    sessions::revoke(&conn, session.id).await?;
    Ok(())
}

pub async fn me(app: &App, actor: &Actor) -> ServiceResult<MeView> {
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, actor.user_id.0).await?.ok_or(ServiceError::Unauthenticated)?;
    Ok(MeView { unused_recovery_codes: credentials::unused_recovery_codes(&conn, actor.user_id.0).await? as u32, user: row.view })
}

pub async fn change_password(app: &App, actor: &Actor, req: PasswordChange) -> ServiceResult<()> {
    validate_password(&req.new_password)?;
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, actor.user_id.0).await?.ok_or(ServiceError::Unauthenticated)?;
    if !verify_password(req.current_password, row.password_hash).await {
        return Err(ServiceError::validation("current_password", "The current password is not correct."));
    }
    let hash = hash_password(req.new_password).await?;
    credentials::set_password(&conn, actor.user_id.0, &hash, &app.clock.now_text()).await?;
    sessions::revoke_others(&conn, actor.user_id.0, actor.session_id).await?;
    audit::log(app, Some(actor), "password_changed", "ok", None, "").await;
    Ok(())
}

// ---------------- two-step verification ----------------

pub async fn totp_start(app: &App, actor: &Actor) -> ServiceResult<TotpEnrolment> {
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, actor.user_id.0).await?.ok_or(ServiceError::Unauthenticated)?;
    if row.view.mfa_enabled {
        return Err(ServiceError::conflict("Two-step verification is already on."));
    }
    let secret = auth::new_totp_secret();
    credentials::set_totp_secret(&conn, actor.user_id.0, &secret, &app.clock.now_text()).await?;
    Ok(TotpEnrolment { otpauth_url: auth::otpauth_url(&secret, &actor.username)?, secret })
}

fn fresh_codes() -> (Vec<String>, Vec<String>) {
    let codes = auth::generate_recovery_codes();
    let hashes = codes.iter().map(|c| auth::hash_recovery_code(c)).collect();
    (codes, hashes)
}

pub async fn totp_confirm(app: &App, actor: &Actor, req: TotpConfirm) -> ServiceResult<RecoveryCodes> {
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, actor.user_id.0).await?.ok_or(ServiceError::Unauthenticated)?;
    let secret = row.totp_secret.ok_or_else(|| ServiceError::conflict("Start two-step verification first."))?;
    if !auth::check_totp(&secret, &actor.username, &req.code)? {
        return Err(ServiceError::validation("code", "That code is not correct."));
    }
    credentials::enable_totp(&conn, actor.user_id.0, &app.clock.now_text()).await?;
    let (codes, hashes) = fresh_codes();
    credentials::replace_recovery_codes(&conn, actor.user_id.0, &hashes).await?;
    audit::log(app, Some(actor), "mfa_enabled", "ok", None, "").await;
    Ok(RecoveryCodes { codes })
}

pub async fn totp_disable(app: &App, actor: &Actor, req: TotpDisable) -> ServiceResult<()> {
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, actor.user_id.0).await?.ok_or(ServiceError::Unauthenticated)?;
    if !verify_password(req.current_password, row.password_hash).await {
        return Err(ServiceError::validation("current_password", "The current password is not correct."));
    }
    credentials::disable_totp(&conn, actor.user_id.0, &app.clock.now_text()).await?;
    audit::log(app, Some(actor), "mfa_disabled", "ok", None, "").await;
    Ok(())
}

pub async fn recovery_codes_regenerate(app: &App, actor: &Actor) -> ServiceResult<RecoveryCodes> {
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, actor.user_id.0).await?.ok_or(ServiceError::Unauthenticated)?;
    if !row.view.mfa_enabled {
        return Err(ServiceError::conflict("Turn on two-step verification first."));
    }
    let (codes, hashes) = fresh_codes();
    credentials::replace_recovery_codes(&conn, actor.user_id.0, &hashes).await?;
    audit::log(app, Some(actor), "recovery_codes_regenerated", "ok", None, "").await;
    Ok(RecoveryCodes { codes })
}

/// Used by tests and the admin tools to build an `Actor` for a stored user.
pub async fn actor_for_user(app: &App, user_id: i64, request_id: &str) -> ServiceResult<Actor> {
    let conn = app.db.conn().await?;
    let row = credentials::find_by_id(&conn, user_id).await?.ok_or(ServiceError::NotFound)?;
    Ok(Actor {
        user_id: UserId(user_id),
        username: row.view.username,
        role: match row.view.role {
            Role::Admin => Role::Admin,
            Role::Member => Role::Member,
        },
        session_id: 0,
        request_id: request_id.to_string(),
        ip: None,
    })
}
