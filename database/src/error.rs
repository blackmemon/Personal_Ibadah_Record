use std::fmt;

/// The one error type of this crate.
#[derive(Debug)]
pub enum DbError {
    /// A unique constraint failed (duplicate key).
    Duplicate,
    /// Any other constraint (CHECK, foreign key, not null).
    Constraint(String),
    Io(String),
    Sql(String),
}

pub type DbResult<T> = Result<T, DbError>;

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DbError::Duplicate => write!(f, "duplicate key"),
            DbError::Constraint(m) => write!(f, "constraint failed: {m}"),
            DbError::Io(m) => write!(f, "io error: {m}"),
            DbError::Sql(m) => write!(f, "database error: {m}"),
        }
    }
}

impl std::error::Error for DbError {}

impl From<libsql::Error> for DbError {
    fn from(e: libsql::Error) -> Self {
        let text = e.to_string();
        if text.contains("UNIQUE constraint failed") {
            DbError::Duplicate
        } else if text.contains("constraint failed") || text.contains("FOREIGN KEY") {
            DbError::Constraint(text)
        } else {
            DbError::Sql(text)
        }
    }
}
