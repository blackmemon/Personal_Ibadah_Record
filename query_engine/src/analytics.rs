//! Generic aggregations and grouping over any registered module (same permissions, same filters).

use auth::Actor;
use database::params_from_iter;
use serde_json::{Map, Value as Json};
use shared::query::FilterNode;

use crate::core::{json_of, QueryEngine};
use crate::error::{QueryError, QueryResult};
use crate::filters::{self, Params};
use crate::permissions::{require_field, require_module, scope_sql};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agg {
    Count,
    Sum,
    Avg,
    Min,
    Max,
}

#[derive(Clone, Debug)]
pub struct Measure {
    pub agg: Agg,
    /// Field id (not needed for `Count`).
    pub field: Option<String>,
    pub alias: String,
}

#[derive(Clone, Debug)]
pub enum GroupBy {
    None,
    Field(String),
    /// Calendar year of a date field.
    Year(String),
}

fn safe_alias(alias: &str) -> QueryResult<()> {
    if alias.is_empty() || alias.len() > 40 || !alias.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(QueryError::invalid("alias", "must be letters, digits or underscore"));
    }
    Ok(())
}

impl QueryEngine {
    /// One row per group (or a single row without grouping): `{ "group": .., alias: value, ... }`.
    pub async fn aggregate(
        &self,
        conn: &database::Connection,
        actor: &Actor,
        module: &str,
        group_by: &GroupBy,
        measures: &[Measure],
        filter: Option<&FilterNode>,
    ) -> QueryResult<Vec<Map<String, Json>>> {
        let m = self.registry().get(module)?;
        require_module(actor, m)?;
        if measures.is_empty() || measures.len() > 10 {
            return Err(QueryError::invalid("measures", "needs 1 to 10 measures"));
        }
        let mut select = Vec::new();
        let mut group_sql = None;
        match group_by {
            GroupBy::None => {}
            GroupBy::Field(id) => {
                let f = require_field(actor, m, id)?;
                select.push(format!("({}) AS grp", f.sql));
                group_sql = Some("grp".to_string());
            }
            GroupBy::Year(id) => {
                let f = require_field(actor, m, id)?;
                select.push(format!("CAST(strftime('%Y', {}) AS INTEGER) AS grp", f.sql));
                group_sql = Some("grp".to_string());
            }
        }
        let offset = select.len();
        for ms in measures {
            safe_alias(&ms.alias)?;
            let expr = match (ms.agg, &ms.field) {
                (Agg::Count, _) => "COUNT(*)".to_string(),
                (agg, Some(id)) => {
                    let f = require_field(actor, m, id)?;
                    let name = match agg {
                        Agg::Sum => "SUM",
                        Agg::Avg => "AVG",
                        Agg::Min => "MIN",
                        Agg::Max => "MAX",
                        Agg::Count => unreachable!(),
                    };
                    format!("{name}({})", f.sql)
                }
                (_, None) => return Err(QueryError::invalid(&ms.alias, "needs a field")),
            };
            select.push(format!("{expr} AS {}", ms.alias));
        }
        let mut p = Params::default();
        let (scope, sp) = scope_sql(actor, m, 1);
        p.values.extend(sp);
        let mut conditions = vec![scope];
        if let Some(f) = filter {
            conditions.push(filters::build(actor, m, f, &mut p)?);
        }
        let mut sql = format!("SELECT {} FROM {} WHERE {}", select.join(", "), m.table, conditions.join(" AND "));
        if let Some(g) = &group_sql {
            sql.push_str(&format!(" GROUP BY {g} ORDER BY {g}"));
        }
        let mut rows = conn.query(&sql, params_from_iter(p.values)).await?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().await? {
            let mut map = Map::new();
            if group_sql.is_some() {
                map.insert("group".into(), json_of(shared::query::FieldKind::Text, row.get_value(0)?));
            }
            for (i, ms) in measures.iter().enumerate() {
                map.insert(ms.alias.clone(), json_of(shared::query::FieldKind::Decimal, row.get_value((offset + i) as i32)?));
            }
            out.push(map);
        }
        Ok(out)
    }
}
