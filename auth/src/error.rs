use std::fmt;

use database::DbError;

/// The one error type of this crate.
#[derive(Debug)]
pub enum AuthError {
    NotAuthenticated,
    BadCredentials,
    Forbidden,
    CsrfFailed,
    RateLimited,
    MfaRequired,
    Db(DbError),
    Internal(String),
}

pub type AuthResult<T> = Result<T, AuthError>;

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::NotAuthenticated => write!(f, "not authenticated"),
            AuthError::BadCredentials => write!(f, "incorrect username or password"),
            AuthError::Forbidden => write!(f, "forbidden"),
            AuthError::CsrfFailed => write!(f, "csrf check failed"),
            AuthError::RateLimited => write!(f, "rate limited"),
            AuthError::MfaRequired => write!(f, "second step required"),
            AuthError::Db(e) => write!(f, "{e}"),
            AuthError::Internal(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for AuthError {}

impl From<DbError> for AuthError {
    fn from(e: DbError) -> Self {
        AuthError::Db(e)
    }
}

impl From<std::convert::Infallible> for AuthError {
    fn from(e: std::convert::Infallible) -> Self {
        match e {}
    }
}
