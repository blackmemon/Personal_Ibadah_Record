//! CSV export of "everything that matches", formula-safe, through the same engine.

use auth::Actor;
use serde_json::Value as Json;
use shared::query::QueryRequest;

use crate::core::QueryEngine;
use crate::error::{QueryError, QueryResult};
use crate::permissions::require_module;

pub struct ExportedFile {
    pub file_name: String,
    pub csv: String,
    pub rows: usize,
}

/// Protect against spreadsheet formula injection.
pub fn escape_cell(text: &str) -> String {
    match text.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{text}"),
        _ => text.to_string(),
    }
}

fn cell(v: &Json) -> String {
    match v {
        Json::Null => String::new(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) => n.to_string(),
        Json::String(s) => escape_cell(s),
        other => escape_cell(&other.to_string()),
    }
}

impl QueryEngine {
    pub async fn export_csv(&self, conn: &database::Connection, actor: &Actor, module: &str, req: &QueryRequest) -> QueryResult<ExportedFile> {
        let m = self.registry().get(module)?;
        require_module(actor, m)?;
        match m.export_permission {
            Some(p) if actor.can(p) => {}
            _ => return Err(QueryError::Forbidden),
        }
        let rows = self.fetch_all(conn, actor, module, req.filter.as_ref(), req.columns.clone(), req.sort.clone()).await?;
        let schema = self.schema(actor, module)?;
        let ids: Vec<String> = match &req.columns {
            Some(c) if !c.is_empty() => c.clone(),
            _ => schema.fields.iter().filter(|f| m.fields.iter().any(|d| d.id == f.id && d.display)).map(|f| f.id.clone()).collect(),
        };
        let mut w = csv::Writer::from_writer(Vec::new());
        let header: Vec<String> =
            ids.iter().map(|id| schema.fields.iter().find(|f| &f.id == id).map(|f| f.label.clone()).unwrap_or_else(|| id.clone())).collect();
        w.write_record(&header).map_err(|_| QueryError::invalid("export", "could not write the file"))?;
        for r in &rows {
            let line: Vec<String> = ids.iter().map(|id| cell(r.get(id).unwrap_or(&Json::Null))).collect();
            w.write_record(&line).map_err(|_| QueryError::invalid("export", "could not write the file"))?;
        }
        let csv = String::from_utf8(w.into_inner().unwrap_or_default()).unwrap_or_default();
        Ok(ExportedFile { file_name: format!("{module}.csv"), csv, rows: rows.len() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_cells_are_neutralised() {
        for s in ["=1+1", "+1", "-1", "@SUM", "\tx"] {
            assert_eq!(escape_cell(s), format!("'{s}"));
        }
        assert_eq!(escape_cell("plain"), "plain");
        assert_eq!(cell(&Json::Null), "");
        assert_eq!(cell(&serde_json::json!(true)), "true");
    }
}
