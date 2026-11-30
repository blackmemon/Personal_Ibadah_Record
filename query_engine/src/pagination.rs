//! Offset paging for small bounded sets and keyset (cursor) paging for large ones.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use database::Value as Sql;
use shared::query::{FieldKind, PageRequest};

use crate::error::{QueryError, QueryResult};
use crate::filters::Params;
use crate::sorting::ResolvedSort;

#[derive(Debug, Clone, PartialEq)]
pub enum Window {
    Offset { page: u32, size: u32 },
    Cursor { after: Option<Vec<serde_json::Value>>, size: u32 },
}

impl Window {
    pub fn size(&self) -> u32 {
        match self {
            Window::Offset { size, .. } | Window::Cursor { size, .. } => *size,
        }
    }
}

pub fn encode_cursor(values: &[serde_json::Value]) -> String {
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(values).unwrap_or_default())
}

pub fn decode_cursor(text: &str) -> QueryResult<Vec<serde_json::Value>> {
    let bytes = URL_SAFE_NO_PAD.decode(text).map_err(|_| QueryError::invalid("page", "the cursor is not valid"))?;
    serde_json::from_slice(&bytes).map_err(|_| QueryError::invalid("page", "the cursor is not valid"))
}

pub fn resolve(page: &PageRequest, max: u32) -> QueryResult<Window> {
    let clamp = |s: u32| s.clamp(1, max);
    match page {
        PageRequest::Offset { page, size } => {
            if *page == 0 || *page > 1_000_000 {
                return Err(QueryError::invalid("page", "page must be 1 or more"));
            }
            Ok(Window::Offset { page: *page, size: clamp(*size) })
        }
        PageRequest::Cursor { after, size } => {
            let after = after.as_deref().map(decode_cursor).transpose()?;
            Ok(Window::Cursor { after, size: clamp(*size) })
        }
    }
}

fn bind(kind: Option<FieldKind>, v: &serde_json::Value) -> QueryResult<Sql> {
    let bad = || QueryError::invalid("page", "the cursor does not match this sort order");
    match (kind, v) {
        (_, serde_json::Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                Ok(Sql::Integer(i))
            } else {
                n.as_f64().map(Sql::Real).ok_or_else(bad)
            }
        }
        (_, serde_json::Value::String(s)) => Ok(Sql::Text(s.clone())),
        (_, serde_json::Value::Bool(b)) => Ok(Sql::Integer(*b as i64)),
        _ => Err(bad()),
    }
}

/// Keyset condition: rows strictly after the cursor row in the given sort order.
/// For keys k1..kn: OR over i of (k1 = v1 AND ... AND k(i-1) = v(i-1) AND ki > vi) (< for descending).
pub fn keyset_condition(keys: &[ResolvedSort<'_>], after: &[serde_json::Value], p: &mut Params) -> QueryResult<String> {
    if after.len() != keys.len() {
        return Err(QueryError::invalid("page", "the cursor does not match this sort order"));
    }
    let mut alternatives = Vec::new();
    for i in 0..keys.len() {
        let mut parts = Vec::new();
        for (j, key) in keys.iter().enumerate().take(i) {
            let v = bind(key.field.map(|f| f.kind), &after[j])?;
            parts.push(format!("{} = {}", key.expr, p.push(v)));
        }
        let key = &keys[i];
        let v = bind(key.field.map(|f| f.kind), &after[i])?;
        parts.push(format!("{} {} {}", key.expr, if key.descending { "<" } else { ">" }, p.push(v)));
        alternatives.push(format!("({})", parts.join(" AND ")));
    }
    Ok(format!("({})", alternatives.join(" OR ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trip_and_garbage() {
        let v = vec![serde_json::json!("2026-01-01"), serde_json::json!(7)];
        assert_eq!(decode_cursor(&encode_cursor(&v)).unwrap(), v);
        assert!(decode_cursor("***").is_err());
        assert!(decode_cursor(&URL_SAFE_NO_PAD.encode(b"not json")).is_err());
    }

    #[test]
    fn page_size_is_clamped_and_zero_page_refused() {
        assert_eq!(resolve(&PageRequest::Offset { page: 1, size: 9999 }, 100).unwrap().size(), 100);
        assert_eq!(resolve(&PageRequest::Offset { page: 1, size: 0 }, 100).unwrap().size(), 1);
        assert!(resolve(&PageRequest::Offset { page: 0, size: 10 }, 100).is_err());
    }
}
