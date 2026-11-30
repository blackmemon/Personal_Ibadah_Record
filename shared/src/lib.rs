//! Shared contracts. Depends on no other project crate and on no I/O library.
//! See `shared/README.md` for the module registry.

pub mod auth;
pub mod errors;
pub mod format;
pub mod ids;
pub mod jobs;
pub mod modules;
pub mod paging;
pub mod query;
pub mod session;
pub mod time;
