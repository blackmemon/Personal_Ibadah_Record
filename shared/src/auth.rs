use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

/// First-run set-up (the very first account becomes the administrator).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupRequest {
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MfaVerify {
    /// A 6 digit authenticator code or a recovery code.
    pub code: String,
}

/// Answer of `POST /auth/login`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LoginOutcome {
    /// Signed in.
    Done { session: crate::session::SessionInfo },
    /// The password was right; a second step is needed. The token goes in `X-CSRF-Token` of the verify call.
    MfaRequired { csrf_token: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordChange {
    pub current_password: String,
    pub new_password: String,
}

/// Pre-login CSRF token (login and set-up forms).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CsrfToken {
    pub csrf_token: String,
    pub needs_setup: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TotpEnrolment {
    /// `otpauth://` link for authenticator apps.
    pub otpauth_url: String,
    /// The same secret as text for manual entry.
    pub secret: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TotpConfirm {
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecoveryCodes {
    /// Shown once. Only hashes are stored.
    pub codes: Vec<String>,
}

/// `GET /me`: the signed-in person plus how many recovery codes are still unused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeView {
    pub user: crate::modules::users::UserView,
    pub unused_recovery_codes: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TotpDisable {
    pub current_password: String,
}
