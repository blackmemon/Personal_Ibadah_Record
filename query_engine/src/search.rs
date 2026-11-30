//! Global search across the approved (searchable) fields.

use auth::Actor;
use shared::query::{SearchMode, SearchTerm};

use crate::error::{QueryError, QueryResult};
use crate::filters::{escape_like, Params, MAX_TEXT};
use crate::permissions::require_field;
use crate::registry::{FieldDef, ModuleDef};
use database::Value as Sql;

pub const MAX_TOKENS: usize = 8;

fn searchable_fields<'a>(actor: &Actor, module: &'a ModuleDef, wanted: &Option<Vec<String>>) -> QueryResult<Vec<&'a FieldDef>> {
    let fields: Vec<&FieldDef> = match wanted {
        Some(ids) => ids.iter().map(|id| require_field(actor, module, id)).collect::<QueryResult<_>>()?,
        None => module.fields.iter().filter(|f| f.searchable && f.permission.is_none_or(|p| actor.can(p))).collect(),
    };
    if let Some(f) = fields.iter().find(|f| !f.searchable) {
        return Err(QueryError::invalid(f.id, "cannot be searched"));
    }
    if fields.is_empty() {
        return Err(QueryError::invalid("search", "this module has no searchable fields"));
    }
    Ok(fields)
}

pub fn build(actor: &Actor, module: &ModuleDef, term: &SearchTerm, p: &mut Params) -> QueryResult<Option<String>> {
    let text = term.text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().count() > MAX_TEXT {
        return Err(QueryError::invalid("search", "search text is too long"));
    }
    let fields = searchable_fields(actor, module, &term.fields)?;
    let like = |p: &mut Params, f: &FieldDef, pattern: String| format!("({}) LIKE {} ESCAPE '\\'", f.sql, p.push(Sql::Text(pattern)));
    let sql = match term.mode {
        SearchMode::Exact => {
            let v = p.push(Sql::Text(text.to_string()));
            let parts: Vec<String> = fields.iter().map(|f| format!("({}) = {v} COLLATE NOCASE", f.sql)).collect();
            format!("({})", parts.join(" OR "))
        }
        SearchMode::Prefix => {
            let pattern = format!("{}%", escape_like(text));
            let parts: Vec<String> = fields.iter().map(|f| like(p, f, pattern.clone())).collect();
            format!("({})", parts.join(" OR "))
        }
        SearchMode::Substring => {
            let pattern = format!("%{}%", escape_like(text));
            let parts: Vec<String> = fields.iter().map(|f| like(p, f, pattern.clone())).collect();
            format!("({})", parts.join(" OR "))
        }
        // Fuzzy: every word must appear in at least one field, in any order.
        SearchMode::Fuzzy => {
            let tokens: Vec<&str> = text.split_whitespace().take(MAX_TOKENS).collect();
            let per_token: Vec<String> = tokens
                .iter()
                .map(|t| {
                    let pattern = format!("%{}%", escape_like(t));
                    let parts: Vec<String> = fields.iter().map(|f| like(p, f, pattern.clone())).collect();
                    format!("({})", parts.join(" OR "))
                })
                .collect();
            format!("({})", per_token.join(" AND "))
        }
    };
    Ok(Some(sql))
}
