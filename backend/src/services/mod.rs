//! Application services: one function per use case. Services take typed input from `shared/` and an `Actor`.

pub mod account;
pub mod backup;
pub mod idempotency;
pub mod imports;
pub mod metrics;
pub mod query;
pub mod records;
pub mod users;

use auth::Actor;

use crate::core::{ServiceError, ServiceResult};

/// `If-Match` is required for updates and deletes.
pub fn require_version(if_match: Option<i64>) -> ServiceResult<i64> {
    if_match.ok_or(ServiceError::PreconditionRequired)
}

pub fn require(actor: &Actor, permission: &str) -> ServiceResult<()> {
    actor.require(permission).map_err(ServiceError::from)
}
