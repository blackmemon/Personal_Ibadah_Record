//! Append-only audit events (never notes, amounts or passwords).

use auth::Actor;

use crate::core::App;
use crate::repositories::audit::{append, AuditLine};

/// Log one event. A failure to audit is logged but never breaks the request.
pub async fn log(app: &App, who: Option<&Actor>, event: &str, result: &str, record: Option<(&str, i64)>, detail: &str) {
    let role = who.map(|a| a.role.as_str());
    let line = AuditLine {
        at: &app.clock.now_text(),
        actor_id: who.map(|a| a.user_id.0),
        actor_name: who.map(|a| a.username.as_str()),
        role,
        ip: who.and_then(|a| a.ip.as_deref()),
        event,
        result,
        record_type: record.map(|r| r.0),
        record_id: record.map(|r| r.1),
        session_id: who.map(|a| a.session_id),
        detail,
    };
    let outcome = async {
        let conn = app.db.conn().await?;
        append(&conn, &line).await
    }
    .await;
    if let Err(e) = outcome {
        tracing::error!("could not write audit entry {event}: {e}");
    }
}

/// Events before anybody is signed in (failed logins, set-up).
pub async fn log_anonymous(app: &App, name: Option<&str>, ip: Option<&str>, event: &str, result: &str, detail: &str) {
    let line = AuditLine {
        at: &app.clock.now_text(),
        actor_id: None,
        actor_name: name,
        role: None,
        ip,
        event,
        result,
        record_type: None,
        record_id: None,
        session_id: None,
        detail,
    };
    let outcome = async {
        let conn = app.db.conn().await?;
        append(&conn, &line).await
    }
    .await;
    if let Err(e) = outcome {
        tracing::error!("could not write audit entry {event}: {e}");
    }
}
