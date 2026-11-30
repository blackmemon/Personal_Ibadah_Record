//! Authentication primitives. Orchestration (login flow, audit) lives in `backend/services`.

mod actor;
mod clock;
mod csrf;
mod error;
mod password;
pub mod sessions;
mod store;
mod tokens;
mod totp;

pub use actor::Actor;
pub use clock::Clock;
pub use csrf::{csrf_cookie, new_csrf_token, same_token, CSRF_COOKIE};
pub use error::{AuthError, AuthResult};
pub use password::{hash_password, verify_password};
pub use store::{Credentials, UserRow};
pub use tokens::{hash_token, new_session_token};
pub use totp::{check_totp, generate_recovery_codes, hash_recovery_code, new_totp_secret, otpauth_url};

pub use shared::modules::users::{perm, permissions_for, Role};
pub mod credentials {
    pub use crate::store::*;
}
