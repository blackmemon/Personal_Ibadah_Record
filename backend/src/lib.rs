//! Application services. `gateway -> services -> domain + repositories`.
//! The gateway holds no business rules; services know nothing about HTTP.

pub mod audit;
pub mod core;
pub mod domain;
pub mod exports;
pub mod jobs;
pub mod modules;
pub mod outbox;
pub mod reports;
pub mod repositories;
pub mod services;
pub mod settings;

pub use core::{App, ServiceError, ServiceResult};
