//! Sign-in, lock-out, two-step verification, sessions and passwords.

#[path = "../support/mod.rs"]
mod support;

use auth::sessions;
use backend::services::{account, query, users};
use backend::ServiceError;
use shared::auth::*;
use shared::modules::users::UserPatch;
use shared::query::*;
use support::*;

fn login(name: &str, pw: &str) -> LoginRequest {
    LoginRequest { username: name.into(), password: pw.into() }
}

async fn authenticate(e: &Env, token: &str) -> Result<sessions::Session, auth::AuthError> {
    let conn = e.app.db.conn().await.unwrap();
    sessions::authenticate(&conn, &e.app.settings, &e.app.clock, token).await
}

#[tokio::test]
async fn setup_works_exactly_once_and_enforces_password_rules() {
    let e = env().await;
    assert!(account::needs_setup(&e.app).await.unwrap());
    assert!(account::setup(&e.app, SetupRequest { username: "root".into(), password: "short".into() }, None).await.is_err());
    assert!(account::setup(&e.app, SetupRequest { username: "bad name!".into(), password: PASSWORD.into() }, None).await.is_err());
    let s = account::setup(&e.app, SetupRequest { username: "Root".into(), password: PASSWORD.into() }, None).await.unwrap();
    assert_eq!(s.info.user.role, shared::modules::users::Role::Admin);
    assert!(s.info.permissions.contains(&"users.manage".to_string()));
    assert!(!account::needs_setup(&e.app).await.unwrap());
    let second = account::setup(&e.app, SetupRequest { username: "other".into(), password: PASSWORD.into() }, None).await;
    assert!(matches!(second, Err(ServiceError::Conflict { .. })), "no second administrator through set-up");
}

#[tokio::test]
async fn login_errors_are_identical_for_unknown_and_wrong_password() {
    let e = env().await;
    admin(&e, "sara").await;
    let wrong = account::login(&e.app, login("sara", "not the password"), None, None).await.err().unwrap();
    let unknown = account::login(&e.app, login("nobody", "not the password"), None, None).await.err().unwrap();
    assert!(matches!(wrong, ServiceError::BadCredentials) && matches!(unknown, ServiceError::BadCredentials));
    let (outcome, started) = account::login(&e.app, login("SARA", PASSWORD), Some("203.0.113.9"), None).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Done { .. }));
    assert!(authenticate(&e, &started.token).await.is_ok());
}

#[tokio::test]
async fn lockout_after_five_failures_then_unlocks_with_time() {
    let e = env().await;
    admin(&e, "sara").await;
    for _ in 0..5 {
        assert!(matches!(account::login(&e.app, login("sara", "wrong password!"), None, None).await.err().unwrap(), ServiceError::BadCredentials));
    }
    let locked = account::login(&e.app, login("sara", PASSWORD), None, None).await.err().unwrap();
    assert!(matches!(locked, ServiceError::RateLimited), "even the right password is refused while locked");
    e.app.clock.advance(15 * 60 + 5);
    assert!(account::login(&e.app, login("sara", PASSWORD), None, None).await.is_ok());
    // a successful sign-in resets the counter
    for _ in 0..4 {
        let _ = account::login(&e.app, login("sara", "wrong password!"), None, None).await;
    }
    assert!(account::login(&e.app, login("sara", PASSWORD), None, None).await.is_ok());
}

#[tokio::test]
async fn long_lockout_after_many_failures_in_a_day() {
    let e = env().await;
    admin(&e, "sara").await;
    for round in 0..3 {
        for _ in 0..5 {
            let _ = account::login(&e.app, login("sara", "wrong password!"), None, None).await;
        }
        if round < 2 {
            e.app.clock.advance(16 * 60);
        }
    }
    e.app.clock.advance(16 * 60);
    let r = account::login(&e.app, login("sara", PASSWORD), None, None).await.err().unwrap();
    assert!(matches!(r, ServiceError::RateLimited), "15 failures within 24 hours lock the account for the day");
    e.app.clock.advance(24 * 3600);
    assert!(account::login(&e.app, login("sara", PASSWORD), None, None).await.is_ok());
}

#[tokio::test]
async fn idle_timeout_hard_limit_logout_and_rotation() {
    let e = env().await;
    let adm = admin(&e, "sara").await;
    let (_, s1) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    e.app.clock.advance(19 * 60);
    assert!(authenticate(&e, &s1.token).await.is_ok(), "activity inside the window keeps the session alive");
    e.app.clock.advance(19 * 60);
    assert!(authenticate(&e, &s1.token).await.is_ok(), "the idle window restarted");
    e.app.clock.advance(21 * 60);
    assert!(matches!(authenticate(&e, &s1.token).await, Err(auth::AuthError::NotAuthenticated)), "20 minutes idle ends the session");

    let (_, s2) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    for _ in 0..30 {
        e.app.clock.advance(50 * 60);
        if authenticate(&e, &s2.token).await.is_err() {
            break;
        }
    }
    assert!(authenticate(&e, &s2.token).await.is_err(), "24 hours is a hard limit even with constant activity");

    let (_, s3) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let (_, s4) = account::login(&e.app, login("sara", PASSWORD), None, Some(&s3.token)).await.unwrap();
    assert!(authenticate(&e, &s3.token).await.is_err(), "rotation: the previous session dies at login");
    let session = authenticate(&e, &s4.token).await.unwrap();
    let actor = account::actor_of(&session, "r", None);
    account::logout(&e.app, &actor).await.unwrap();
    assert!(authenticate(&e, &s4.token).await.is_err(), "logout is invalidated on the server");
    assert_eq!(adm.username, "sara");
}

#[tokio::test]
async fn deactivating_or_resetting_a_person_ends_their_sessions() {
    let e = env().await;
    let adm = admin(&e, "root").await;
    let sara = member(&e, &adm, "sara").await;
    let (_, s) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let u = users::get(&e.app, &adm, sara.user_id.0).await.unwrap();
    let u = users::patch(&e.app, &adm, u.id, Some(u.row_version), UserPatch { active: Some(false), ..Default::default() }).await.unwrap();
    assert!(authenticate(&e, &s.token).await.is_err());
    assert!(
        matches!(account::login(&e.app, login("sara", PASSWORD), None, None).await.err().unwrap(), ServiceError::BadCredentials),
        "no hint that the account exists but is off"
    );
    users::patch(
        &e.app,
        &adm,
        u.id,
        Some(u.row_version),
        UserPatch { active: Some(true), password: Some("a brand new password".into()), ..Default::default() },
    )
    .await
    .unwrap();
    assert!(account::login(&e.app, login("sara", PASSWORD), None, None).await.is_err(), "old password no longer works");
    assert!(account::login(&e.app, login("sara", "a brand new password"), None, None).await.is_ok());
}

#[tokio::test]
async fn password_change_needs_the_current_password_and_signs_out_other_devices() {
    let e = env().await;
    admin(&e, "sara").await;
    let (_, here) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let (_, other) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let actor = account::actor_of(&authenticate(&e, &here.token).await.unwrap(), "r", None);
    let bad =
        account::change_password(&e.app, &actor, PasswordChange { current_password: "nope nope nope".into(), new_password: "another long password".into() })
            .await;
    assert!(matches!(bad, Err(ServiceError::Validation(_))));
    let weak = account::change_password(&e.app, &actor, PasswordChange { current_password: PASSWORD.into(), new_password: "short".into() }).await;
    assert!(matches!(weak, Err(ServiceError::Validation(_))));
    account::change_password(&e.app, &actor, PasswordChange { current_password: PASSWORD.into(), new_password: "another long password".into() }).await.unwrap();
    assert!(authenticate(&e, &here.token).await.is_ok());
    assert!(authenticate(&e, &other.token).await.is_err());
    assert!(account::login(&e.app, login("sara", "another long password"), None, None).await.is_ok());
}

fn code_now(secret: &str) -> String {
    let bytes = totp_rs::Secret::Encoded(secret.to_string()).to_bytes().unwrap();
    totp_rs::TOTP::new(totp_rs::Algorithm::SHA1, 6, 1, 30, bytes, None, "x".into()).unwrap().generate_current().unwrap()
}

#[tokio::test]
async fn two_step_verification_end_to_end() {
    let e = env().await;
    admin(&e, "sara").await;
    let (_, s) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let actor = account::actor_of(&authenticate(&e, &s.token).await.unwrap(), "r", None);
    let enrol = account::totp_start(&e.app, &actor).await.unwrap();
    assert!(enrol.otpauth_url.starts_with("otpauth://totp/"));
    assert!(account::totp_confirm(&e.app, &actor, TotpConfirm { code: "000000".into() }).await.is_err() || code_now(&enrol.secret) == "000000");
    let codes = account::totp_confirm(&e.app, &actor, TotpConfirm { code: code_now(&enrol.secret) }).await.unwrap();
    assert_eq!(codes.codes.len(), 10);
    assert_eq!(account::me(&e.app, &actor).await.unwrap().unused_recovery_codes, 10);

    // sign in again: password alone is not enough
    let (outcome, pending) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::MfaRequired { .. }));
    let session = authenticate(&e, &pending.token).await.unwrap();
    assert!(session.mfa_pending);
    let wrong = account::mfa_verify(&e.app, &session, MfaVerify { code: "123456".into() }, None).await;
    assert!(wrong.is_err() || code_now(&enrol.secret) == "123456");
    let info = account::mfa_verify(&e.app, &session, MfaVerify { code: code_now(&enrol.secret) }, None).await.unwrap();
    assert!(info.user.mfa_enabled);
    assert!(!authenticate(&e, &pending.token).await.unwrap().mfa_pending);

    // a recovery code works once
    let (_, pending2) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let s2 = authenticate(&e, &pending2.token).await.unwrap();
    account::mfa_verify(&e.app, &s2, MfaVerify { code: codes.codes[0].clone() }, None).await.unwrap();
    let (_, pending3) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let s3 = authenticate(&e, &pending3.token).await.unwrap();
    assert!(account::mfa_verify(&e.app, &s3, MfaVerify { code: codes.codes[0].clone() }, None).await.is_err(), "used codes are dead");
    let new_codes = account::recovery_codes_regenerate(&e.app, &actor).await.unwrap();
    assert!(new_codes.codes.iter().all(|c| !codes.codes.contains(c)));
    assert_eq!(account::me(&e.app, &actor).await.unwrap().unused_recovery_codes, 10);

    // turning it off needs the password
    assert!(account::totp_disable(&e.app, &actor, TotpDisable { current_password: "wrong wrong wrong".into() }).await.is_err());
    account::totp_disable(&e.app, &actor, TotpDisable { current_password: PASSWORD.into() }).await.unwrap();
    let (outcome, _) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Done { .. }));
}

#[tokio::test]
async fn failed_second_steps_count_toward_the_lockout() {
    let e = env().await;
    admin(&e, "sara").await;
    let (_, s) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let actor = account::actor_of(&authenticate(&e, &s.token).await.unwrap(), "r", None);
    let enrol = account::totp_start(&e.app, &actor).await.unwrap();
    account::totp_confirm(&e.app, &actor, TotpConfirm { code: code_now(&enrol.secret) }).await.unwrap();
    let (_, p) = account::login(&e.app, login("sara", PASSWORD), None, None).await.unwrap();
    let session = authenticate(&e, &p.token).await.unwrap();
    let mut refused = 0;
    for i in 0..8 {
        let guess = format!("{:06}", 111_111 + i);
        if matches!(account::mfa_verify(&e.app, &session, MfaVerify { code: guess }, None).await, Err(ServiceError::RateLimited)) {
            refused += 1;
        }
    }
    assert!(refused >= 2, "guessing codes is rate limited");
}

#[tokio::test]
async fn audit_log_records_security_events_without_secrets() {
    let e = env().await;
    let adm = admin(&e, "sara").await;
    let _ = account::login(&e.app, login("sara", "wrong password!"), Some("198.51.100.4"), None).await;
    let _ = account::login(&e.app, login("sara", PASSWORD), Some("198.51.100.4"), None).await;
    let r = query::execute(
        &e.app,
        &adm,
        "audit_log",
        &QueryRequest {
            filter: Some(FilterNode::rule("event", Operator::In, Value::List(vec![Value::Text("login_failed".into()), Value::Text("login".into())]))),
            ..QueryRequest::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(r.total, Some(2));
    let text = serde_json::to_string(&r.rows).unwrap();
    assert!(text.contains("198.51.100.4") && !text.contains(PASSWORD) && !text.contains("wrong password!"));
    assert!(r.rows.iter().any(|row| row["result"] == serde_json::json!("failed")));
}
