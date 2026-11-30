//! Field-level and module-level access.

use auth::Actor;

use crate::error::{QueryError, QueryResult};
use crate::registry::{FieldDef, ModuleDef, OwnerScope};

pub fn require_module(actor: &Actor, module: &ModuleDef) -> QueryResult<()> {
    if actor.can(module.read_permission) {
        Ok(())
    } else {
        Err(QueryError::Forbidden)
    }
}

/// A field the person may not see is reported as unknown, so its existence is not revealed.
pub fn require_field<'a>(actor: &Actor, module: &'a ModuleDef, id: &str) -> QueryResult<&'a FieldDef> {
    let f = module.field(id)?;
    match f.permission {
        Some(p) if !actor.can(p) => Err(QueryError::invalid(id, "unknown field")),
        _ => Ok(f),
    }
}

/// SQL condition and parameters that restrict a module to the rows the person may see.
pub fn scope_sql(actor: &Actor, module: &ModuleDef, first_param: usize) -> (String, Vec<database::Value>) {
    match module.scope {
        OwnerScope::Global => ("1 = 1".to_string(), vec![]),
        OwnerScope::Owner(col) => (format!("{col} = ?{first_param}"), vec![database::Value::Integer(actor.user_id.0)]),
        OwnerScope::OwnerOrSystem(col) => {
            if actor.is_admin() {
                (format!("({col} = ?{first_param} OR {col} IS NULL)"), vec![database::Value::Integer(actor.user_id.0)])
            } else {
                (format!("{col} = ?{first_param}"), vec![database::Value::Integer(actor.user_id.0)])
            }
        }
    }
}

/// Which key of the data-version table covers what this person sees.
pub fn version_owner(actor: &Actor, module: &ModuleDef) -> i64 {
    match module.scope {
        OwnerScope::Global => 0,
        OwnerScope::Owner(_) => actor.user_id.0,
        OwnerScope::OwnerOrSystem(_) => {
            if actor.is_admin() {
                0
            } else {
                actor.user_id.0
            }
        }
    }
}
