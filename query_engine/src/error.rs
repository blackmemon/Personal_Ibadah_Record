use std::fmt;

use database::DbError;

/// The one error type of this crate.
#[derive(Debug)]
pub enum QueryError {
    /// The request is not valid for the module (unknown field, bad operator, bad value, too deep...).
    Invalid {
        field: String,
        message: String,
    },
    Forbidden,
    UnknownModule(String),
    NotFound,
    Duplicate,
    Db(DbError),
}

pub type QueryResult<T> = Result<T, QueryError>;

impl QueryError {
    pub fn invalid(field: &str, message: impl Into<String>) -> Self {
        QueryError::Invalid { field: field.to_string(), message: message.into() }
    }
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QueryError::Invalid { field, message } => write!(f, "{field}: {message}"),
            QueryError::Forbidden => write!(f, "forbidden"),
            QueryError::UnknownModule(m) => write!(f, "unknown module {m}"),
            QueryError::NotFound => write!(f, "not found"),
            QueryError::Duplicate => write!(f, "duplicate"),
            QueryError::Db(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for QueryError {}

impl From<DbError> for QueryError {
    fn from(e: DbError) -> Self {
        QueryError::Db(e)
    }
}

impl From<database::SqlError> for QueryError {
    fn from(e: database::SqlError) -> Self {
        QueryError::Db(DbError::from(e))
    }
}
