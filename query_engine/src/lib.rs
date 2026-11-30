//! One engine for search, filters, sorting, pagination, aggregations, saved queries and exports.
//! A module provides a configuration (`registry::ModuleDef`); it never implements its own engine.

pub mod analytics;
pub mod cache;
pub mod core;
pub mod exports;
pub mod filters;
pub mod pagination;
pub mod permissions;
pub mod registry;
pub mod saved_queries;
pub mod search;
pub mod sorting;

mod error;

pub use crate::core::QueryEngine;
pub use error::{QueryError, QueryResult};
