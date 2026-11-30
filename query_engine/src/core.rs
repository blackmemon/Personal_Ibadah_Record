//! Query orchestration: validate against the registry, build one parameterised statement, run it,
//! map rows to JSON, page, total and cache.

use std::time::Instant;

use auth::Actor;
use database::{params_from_iter, Connection, Value as Sql};
use serde_json::{Map, Value as Json};
use shared::query::{FieldKind, FilterNode, ModuleSchema, PageRequest, QueryRequest, QueryResponse, SortKey};

use crate::cache::{data_version, QueryCache};
use crate::error::{QueryError, QueryResult};
use crate::filters::{self, Params};
use crate::pagination::{self, Window};
use crate::permissions::{require_field, require_module, scope_sql, version_owner};
use crate::registry::{FieldDef, ModuleDef, Registry};
use crate::search;
use crate::sorting::{self, ResolvedSort};

/// Hard stop for "fetch everything that matches" (analytics and exports).
pub const MAX_FETCH_ROWS: u32 = 100_000;

pub struct QueryEngine {
    registry: Registry,
    cache: QueryCache,
}

pub(crate) fn json_of(kind: FieldKind, v: Sql) -> Json {
    match v {
        Sql::Null => Json::Null,
        Sql::Integer(i) => {
            if kind == FieldKind::Boolean {
                Json::Bool(i != 0)
            } else {
                Json::from(i)
            }
        }
        Sql::Real(f) => serde_json::Number::from_f64(f).map(Json::Number).unwrap_or(Json::Null),
        Sql::Text(t) => Json::String(t),
        Sql::Blob(_) => Json::Null,
    }
}

struct Plan<'a> {
    module: &'a ModuleDef,
    columns: Vec<&'a FieldDef>,
    keys: Vec<ResolvedSort<'a>>,
    window: Window,
    where_sql: String,
    where_params: Params,
}

impl QueryEngine {
    pub fn new(registry: Registry) -> Self {
        Self { registry, cache: QueryCache::default() }
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn cache(&self) -> &QueryCache {
        &self.cache
    }

    pub fn schema(&self, actor: &Actor, module: &str) -> QueryResult<ModuleSchema> {
        let m = self.registry.get(module)?;
        require_module(actor, m)?;
        Ok(m.schema(&|p| actor.can(p)))
    }

    /// Validate and compile a request without running it (used before saving a query).
    pub fn validate(&self, actor: &Actor, module: &str, req: &QueryRequest) -> QueryResult<()> {
        let m = self.registry.get(module)?;
        require_module(actor, m)?;
        let _ = self.plan(actor, m, req)?;
        Ok(())
    }

    fn plan<'a>(&self, actor: &Actor, module: &'a ModuleDef, req: &QueryRequest) -> QueryResult<Plan<'a>> {
        let columns: Vec<&FieldDef> = match &req.columns {
            Some(ids) if !ids.is_empty() => ids.iter().map(|id| require_field(actor, module, id)).collect::<QueryResult<_>>()?,
            _ => module.fields.iter().filter(|f| f.display && f.permission.is_none_or(|p| actor.can(p))).collect(),
        };
        let keys = sorting::resolve(actor, module, &req.sort)?;
        let window = pagination::resolve(&req.page, module.max_page_size)?;

        let mut params = Params::default();
        let (scope, scope_params) = scope_sql(actor, module, 1);
        params.values.extend(scope_params);
        let mut conditions = vec![scope];
        if let Some(f) = &req.filter {
            conditions.push(filters::build(actor, module, f, &mut params)?);
        }
        if let Some(s) = &req.search {
            if let Some(sql) = search::build(actor, module, s, &mut params)? {
                conditions.push(sql);
            }
        }
        Ok(Plan { module, columns, keys, window, where_sql: conditions.join(" AND "), where_params: params })
    }

    fn cache_key(&self, actor: &Actor, module: &ModuleDef, version: i64, req: &QueryRequest) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            module.id,
            actor.user_id.0,
            actor.is_admin() as u8,
            version,
            serde_json::to_string(&serde_json::json!({
                "s": req.search.as_ref().map(|s| (&s.text, format!("{:?}", s.mode), &s.fields)),
                "f": req.filter,
                "o": req.sort,
                "p": req.page,
                "c": req.columns,
                "t": req.totals,
            }))
            .unwrap_or_default()
        )
    }

    pub async fn execute(&self, conn: &Connection, actor: &Actor, module: &str, req: &QueryRequest) -> QueryResult<QueryResponse> {
        let m = self.registry.get(module)?;
        require_module(actor, m)?;
        let version = data_version(conn, m.id, version_owner(actor, m)).await?;
        let key = self.cache_key(actor, m, version, req);
        if let Some(hit) = self.cache.get(&key) {
            return Ok(hit);
        }
        let started = Instant::now();
        let plan = self.plan(actor, m, req)?;
        let mut resp = self.run(conn, &plan, req).await?;
        resp.took_ms = Some(started.elapsed().as_millis().min(u32::MAX as u128) as u32);
        self.cache.put(key, resp.clone());
        Ok(resp)
    }

    async fn run(&self, conn: &Connection, plan: &Plan<'_>, req: &QueryRequest) -> QueryResult<QueryResponse> {
        let m = plan.module;
        let mut p = Params { values: plan.where_params.values.clone() };
        let mut where_sql = plan.where_sql.clone();
        if let Window::Cursor { after: Some(after), .. } = &plan.window {
            where_sql = format!("{where_sql} AND {}", pagination::keyset_condition(&plan.keys, after, &mut p)?);
        }

        let mut select: Vec<String> = plan.columns.iter().map(|c| format!("({})", c.sql)).collect();
        let n_cols = select.len();
        for k in &plan.keys {
            select.push(k.expr.clone());
        }
        select.push(m.primary_key.to_string());
        if let Some(rv) = m.row_version {
            select.push(rv.to_string());
        }
        let limit_sql = match &plan.window {
            Window::Offset { page, size } => format!("LIMIT {} OFFSET {}", size, (*page as u64 - 1) * *size as u64),
            Window::Cursor { size, .. } => format!("LIMIT {}", *size as u64 + 1),
        };
        let sql = format!("SELECT {} FROM {} WHERE {} ORDER BY {} {}", select.join(", "), m.table, where_sql, sorting::order_by(&plan.keys), limit_sql);
        let mut rows = conn.query(&sql, params_from_iter(p.values.clone())).await?;
        let mut out: Vec<(Map<String, Json>, Vec<Json>)> = Vec::new();
        while let Some(row) = rows.next().await? {
            let mut map = Map::new();
            for (i, col) in plan.columns.iter().enumerate() {
                map.insert(col.id.to_string(), json_of(col.kind, row.get_value(i as i32)?));
            }
            let key_values: Vec<Json> = plan
                .keys
                .iter()
                .enumerate()
                .map(|(j, k)| Ok(json_of(k.field.map(|f| f.kind).unwrap_or(FieldKind::Integer), row.get_value((n_cols + j) as i32)?)))
                .collect::<QueryResult<_>>()?;
            let pk_index = n_cols + plan.keys.len();
            map.insert("id".to_string(), json_of(FieldKind::Integer, row.get_value(pk_index as i32)?));
            if m.row_version.is_some() {
                map.insert("row_version".to_string(), json_of(FieldKind::Integer, row.get_value(pk_index as i32 + 1)?));
            }
            out.push((map, key_values));
        }

        let (mut next_cursor, mut total) = (None, None);
        if let Window::Cursor { size, .. } = &plan.window {
            if out.len() > *size as usize {
                out.truncate(*size as usize);
                if let Some((_, kv)) = out.last() {
                    if kv.iter().any(Json::is_null) {
                        return Err(QueryError::invalid("page", "cursor paging needs sort fields that are never empty; use page numbers"));
                    }
                    next_cursor = Some(pagination::encode_cursor(kv));
                }
            }
        }
        if matches!(plan.window, Window::Offset { .. }) || req.totals {
            total = Some(self.count(conn, m, &plan.where_sql, &plan.where_params).await?);
        }
        let totals = if req.totals { Some(self.totals(conn, plan).await?) } else { None };
        Ok(QueryResponse { rows: out.into_iter().map(|(m, _)| m).collect(), next_cursor, prev_cursor: None, total, totals, took_ms: None })
    }

    async fn count(&self, conn: &Connection, m: &ModuleDef, where_sql: &str, p: &Params) -> QueryResult<u64> {
        let sql = format!("SELECT COUNT(*) FROM {} WHERE {}", m.table, where_sql);
        let mut rows = conn.query(&sql, params_from_iter(p.values.clone())).await?;
        match rows.next().await? {
            Some(r) => Ok(r.get::<i64>(0)?.max(0) as u64),
            None => Ok(0),
        }
    }

    /// Sums of the summable fields over the WHOLE filtered result (not just the page).
    async fn totals(&self, conn: &Connection, plan: &Plan<'_>) -> QueryResult<Map<String, Json>> {
        let sums: Vec<&&FieldDef> = plan.columns.iter().filter(|c| c.summable).collect();
        let mut out = Map::new();
        out.insert("rows".to_string(), Json::from(self.count(conn, plan.module, &plan.where_sql, &plan.where_params).await?));
        if sums.is_empty() {
            return Ok(out);
        }
        let select: Vec<String> = sums.iter().map(|c| format!("COALESCE(SUM({}), 0)", c.sql)).collect();
        let sql = format!("SELECT {} FROM {} WHERE {}", select.join(", "), plan.module.table, plan.where_sql);
        let mut rows = conn.query(&sql, params_from_iter(plan.where_params.values.clone())).await?;
        if let Some(r) = rows.next().await? {
            for (i, c) in sums.iter().enumerate() {
                out.insert(c.id.to_string(), json_of(c.kind, r.get_value(i as i32)?));
            }
        }
        Ok(out)
    }

    /// Every row that matches (for analytics and exports), in the default order, up to `MAX_FETCH_ROWS`.
    pub async fn fetch_all(
        &self,
        conn: &Connection,
        actor: &Actor,
        module: &str,
        filter: Option<&FilterNode>,
        columns: Option<Vec<String>>,
        sort: Vec<SortKey>,
    ) -> QueryResult<Vec<Map<String, Json>>> {
        let m = self.registry.get(module)?;
        require_module(actor, m)?;
        let mut rows = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let req = QueryRequest {
                search: None,
                filter: filter.cloned(),
                sort: sort.clone(),
                page: PageRequest::Cursor { after: after.clone(), size: m.max_page_size },
                columns: columns.clone(),
                totals: false,
            };
            let plan = self.plan(actor, m, &req)?;
            let page = self.run(conn, &plan, &req).await?;
            rows.extend(page.rows);
            match page.next_cursor {
                Some(c) if (rows.len() as u32) < MAX_FETCH_ROWS => after = Some(c),
                _ => break,
            }
        }
        Ok(rows)
    }
}
