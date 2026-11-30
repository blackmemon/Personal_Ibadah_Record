//! Sort keys are checked against the registry; a unique tie-breaker is always added.

use auth::Actor;
use shared::query::SortKey;

use crate::error::{QueryError, QueryResult};
use crate::permissions::require_field;
use crate::registry::{FieldDef, ModuleDef};

pub const MAX_SORT_KEYS: usize = 3;

pub struct ResolvedSort<'a> {
    pub field: Option<&'a FieldDef>,
    /// SQL expression (a field expression or the primary key).
    pub expr: String,
    pub descending: bool,
}

pub fn resolve<'a>(actor: &Actor, module: &'a ModuleDef, requested: &[SortKey]) -> QueryResult<Vec<ResolvedSort<'a>>> {
    let keys: &[SortKey] = if requested.is_empty() { &module.default_sort } else { requested };
    if keys.len() > MAX_SORT_KEYS {
        return Err(QueryError::invalid("sort", format!("at most {MAX_SORT_KEYS} sort keys")));
    }
    let mut out = Vec::new();
    for k in keys {
        let f = require_field(actor, module, &k.field)?;
        if !f.sortable {
            return Err(QueryError::invalid(f.id, "cannot be sorted"));
        }
        out.push(ResolvedSort { field: Some(f), expr: format!("({})", f.sql), descending: k.descending });
    }
    // unique tie-breaker so paging is stable
    out.push(ResolvedSort { field: None, expr: module.primary_key.to_string(), descending: false });
    Ok(out)
}

pub fn order_by(keys: &[ResolvedSort<'_>]) -> String {
    keys.iter().map(|k| format!("{} {}", k.expr, if k.descending { "DESC" } else { "ASC" })).collect::<Vec<_>>().join(", ")
}
