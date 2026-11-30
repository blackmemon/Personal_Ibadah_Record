use std::fmt;

use auth::AuthError;
use database::DbError;
use query_engine::QueryError;
use shared::errors::{code, FieldError};

use crate::domain::validation::ValidationError;

/// The one error type of this crate (backend/architecture.md section 7).
#[derive(Debug)]
pub enum ServiceError {
    Validation(Vec<FieldError>),
    NotFound,
    Forbidden,
    Unauthenticated,
    BadCredentials,
    MfaRequired,
    /// A business conflict (duplicate key, last administrator, reused idempotency key...).
    Conflict {
        code: &'static str,
        message: String,
    },
    /// `If-Match` did not match the current `row_version`.
    StaleVersion {
        current: i64,
    },
    PreconditionRequired,
    RateLimited,
    TooLarge,
    Unavailable(String),
    Internal(String),
}

pub type ServiceResult<T> = Result<T, ServiceError>;

impl ServiceError {
    pub fn validation(field: &str, message: impl Into<String>) -> Self {
        ServiceError::Validation(vec![FieldError { field: field.to_string(), code: "invalid".to_string(), message: message.into() }])
    }

    pub fn duplicate(message: impl Into<String>) -> Self {
        ServiceError::Conflict { code: code::DUPLICATE, message: message.into() }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        ServiceError::Conflict { code: code::CONFLICT, message: message.into() }
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::Validation(e) => write!(f, "validation failed ({} errors)", e.len()),
            ServiceError::Conflict { message, .. } => write!(f, "{message}"),
            ServiceError::StaleVersion { current } => write!(f, "stale version, current is {current}"),
            ServiceError::Unavailable(m) | ServiceError::Internal(m) => write!(f, "{m}"),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::error::Error for ServiceError {}

impl From<ValidationError> for ServiceError {
    fn from(e: ValidationError) -> Self {
        ServiceError::validation(&e.field, e.message)
    }
}

impl From<DbError> for ServiceError {
    fn from(e: DbError) -> Self {
        match e {
            DbError::Duplicate => ServiceError::duplicate("A record with the same key already exists."),
            DbError::Constraint(m) => {
                tracing::error!("constraint failure: {m}");
                ServiceError::Internal(m)
            }
            other => {
                tracing::error!("database error: {other}");
                ServiceError::Internal(other.to_string())
            }
        }
    }
}

impl From<database::SqlError> for ServiceError {
    fn from(e: database::SqlError) -> Self {
        DbError::from(e).into()
    }
}

impl From<AuthError> for ServiceError {
    fn from(e: AuthError) -> Self {
        match e {
            AuthError::NotAuthenticated => ServiceError::Unauthenticated,
            AuthError::BadCredentials => ServiceError::BadCredentials,
            AuthError::Forbidden | AuthError::CsrfFailed => ServiceError::Forbidden,
            AuthError::RateLimited => ServiceError::RateLimited,
            AuthError::MfaRequired => ServiceError::MfaRequired,
            AuthError::Db(d) => d.into(),
            AuthError::Internal(m) => ServiceError::Internal(m),
        }
    }
}

impl From<QueryError> for ServiceError {
    fn from(e: QueryError) -> Self {
        match e {
            QueryError::Invalid { field, message } => ServiceError::validation(&field, message),
            QueryError::Forbidden => ServiceError::Forbidden,
            QueryError::UnknownModule(_) | QueryError::NotFound => ServiceError::NotFound,
            QueryError::Duplicate => ServiceError::duplicate("A saved query with that name already exists."),
            QueryError::Db(d) => d.into(),
        }
    }
}
