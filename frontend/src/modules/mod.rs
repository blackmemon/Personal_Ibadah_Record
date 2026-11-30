//! Business-area screens of the signed-in app. Each screen has a `State`, a `Msg`, `update`, `view`
//! and (when it opens a drawer or dialog) `overlay`. Screens only use shared components and the shared
//! query UI; they never validate or decide permissions (the backend does).

pub mod add_day;
pub mod admin;
pub mod daily;
pub mod dashboard;
pub mod legal;
pub mod profile;
pub mod sadaqah;
pub mod settings;
pub mod transfer;

use chrono::NaiveDate;
use shared::modules::settings::Settings;
use shared::session::SessionInfo;

use crate::components::badge::Tone;
use crate::navigation::Route;
use crate::services::api::{Api, Failure};

/// What a screen may read.
pub struct Env<'a> {
    pub api: &'a Api,
    pub session: &'a SessionInfo,
    pub settings: &'a Settings,
    pub today: NaiveDate,
}

/// What a screen asks the application to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Toast(Tone, String),
    Navigate(Route),
    EditDay(NaiveDate),
    SettingsChanged(Settings),
    /// The text size the person chose (kept in this browser only).
    TextScale(f32),
    SessionExpired,
}

/// A failure becomes a notice, or ends the session when it expired.
pub fn fail(f: &Failure, fx: &mut Vec<Effect>) {
    if f.is_session_expired() {
        fx.push(Effect::SessionExpired);
    } else {
        fx.push(Effect::Toast(Tone::Error, f.message.clone()));
    }
}

pub fn done(message: impl Into<String>, fx: &mut Vec<Effect>) {
    fx.push(Effect::Toast(Tone::Success, message.into()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_become_notices_and_expiry_ends_the_session() {
        let mut fx = vec![];
        fail(&Failure { status: 422, code: "validation_failed".into(), message: "Enter a date".into(), errors: vec![], current_version: None }, &mut fx);
        assert_eq!(fx, vec![Effect::Toast(Tone::Error, "Enter a date".into())]);
        let mut fx = vec![];
        fail(&Failure { status: 401, code: "not_authenticated".into(), message: "Please sign in.".into(), errors: vec![], current_version: None }, &mut fx);
        assert_eq!(fx, vec![Effect::SessionExpired]);
    }
}
