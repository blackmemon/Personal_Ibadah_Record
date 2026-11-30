//! `application/problem+json` error bodies (backend/api.md section 4).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldError {
    pub field: String,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub status: u16,
    pub code: String,
    pub request_id: String,
    #[serde(default)]
    pub errors: Vec<FieldError>,
}

pub mod code {
    pub const BAD_REQUEST: &str = "bad_request";
    pub const NOT_AUTHENTICATED: &str = "not_authenticated";
    pub const BAD_CREDENTIALS: &str = "bad_credentials";
    pub const FORBIDDEN: &str = "forbidden";
    pub const CSRF_FAILED: &str = "csrf_failed";
    pub const NOT_FOUND: &str = "not_found";
    pub const CONFLICT: &str = "conflict";
    pub const DUPLICATE: &str = "duplicate";
    pub const STALE_VERSION: &str = "stale_version";
    pub const PRECONDITION_REQUIRED: &str = "precondition_required";
    pub const TOO_LARGE: &str = "too_large";
    pub const VALIDATION_FAILED: &str = "validation_failed";
    pub const RATE_LIMITED: &str = "rate_limited";
    pub const UNAVAILABLE: &str = "unavailable";
    pub const INTERNAL: &str = "internal";
    pub const MFA_REQUIRED: &str = "mfa_required";
}

impl Problem {
    /// The first field error, handy for forms that show one message.
    pub fn first_error(&self) -> Option<&FieldError> {
        self.errors.first()
    }

    pub fn message(&self) -> String {
        self.first_error().map(|e| e.message.clone()).unwrap_or_else(|| self.title.clone())
    }
}
