//! The central module registry. Only registered, approved fields can be queried.
//! The mapping from a public field id to a storage column or expression stays here (never in the browser).

use shared::query::{FieldKind, FieldSchema, MetricSchema, ModuleSchema, Operator, SortKey};

use crate::error::{QueryError, QueryResult};

/// Which rows a person may see in a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerScope {
    /// Every row (the module itself is permission-protected, e.g. users and the audit log).
    Global,
    /// Only rows whose column equals the signed-in person.
    Owner(&'static str),
    /// Members: own rows. Admins: own rows plus rows with no owner (system changes).
    OwnerOrSystem(&'static str),
}

#[derive(Clone, Debug)]
pub struct FieldDef {
    pub id: &'static str,
    pub label: &'static str,
    pub kind: FieldKind,
    /// Column or fixed SQL expression. Never user supplied.
    pub sql: &'static str,
    pub searchable: bool,
    pub filterable: bool,
    pub sortable: bool,
    /// Shown by default in results.
    pub display: bool,
    /// Included in the totals row (summed over the whole filtered result).
    pub summable: bool,
    /// Field-level permission needed to see or use the field.
    pub permission: Option<&'static str>,
    pub options: Option<Vec<(&'static str, &'static str)>>,
}

impl FieldDef {
    pub fn new(id: &'static str, label: &'static str, kind: FieldKind, sql: &'static str) -> Self {
        Self { id, label, kind, sql, searchable: false, filterable: true, sortable: true, display: true, summable: false, permission: None, options: None }
    }

    pub fn searchable(mut self) -> Self {
        self.searchable = true;
        self
    }

    pub fn summable(mut self) -> Self {
        self.summable = true;
        self
    }

    pub fn permission(mut self, p: &'static str) -> Self {
        self.permission = Some(p);
        self
    }

    pub fn options(mut self, o: Vec<(&'static str, &'static str)>) -> Self {
        self.options = Some(o);
        self
    }

    pub fn hidden(mut self) -> Self {
        self.display = false;
        self
    }

    pub fn operators(&self) -> Vec<Operator> {
        use Operator::*;
        match self.kind {
            FieldKind::Text => vec![Equals, NotEquals, Contains, NotContains, StartsWith, EndsWith, In, NotIn, IsNull, IsNotNull],
            FieldKind::Integer | FieldKind::Money | FieldKind::Decimal => {
                vec![Equals, NotEquals, GreaterThan, GreaterThanOrEqual, LessThan, LessThanOrEqual, Between, In, IsNull, IsNotNull]
            }
            FieldKind::Date | FieldKind::Timestamp => {
                vec![Equals, NotEquals, DateBefore, DateAfter, DateRange, Between, IsNull, IsNotNull]
            }
            FieldKind::Boolean => vec![Equals, NotEquals],
            FieldKind::Enumeration | FieldKind::Person => vec![Equals, NotEquals, In, NotIn, IsNull, IsNotNull],
        }
    }
}

#[derive(Clone, Debug)]
pub struct MetricDef {
    pub id: &'static str,
    pub label: &'static str,
    pub permission: &'static str,
}

#[derive(Clone, Debug)]
pub struct ModuleDef {
    pub id: &'static str,
    pub label: &'static str,
    pub table: &'static str,
    pub primary_key: &'static str,
    /// Optional `row_version` column, included in rows for optimistic concurrency.
    pub row_version: Option<&'static str>,
    pub scope: OwnerScope,
    pub read_permission: &'static str,
    pub export_permission: Option<&'static str>,
    pub fields: Vec<FieldDef>,
    pub default_sort: Vec<SortKey>,
    pub max_page_size: u32,
    pub max_filter_depth: u32,
    pub metrics: Vec<MetricDef>,
}

impl ModuleDef {
    pub fn field(&self, id: &str) -> QueryResult<&FieldDef> {
        self.fields.iter().find(|f| f.id == id).ok_or_else(|| QueryError::invalid(id, "unknown field"))
    }

    pub fn schema(&self, can: &dyn Fn(&str) -> bool) -> ModuleSchema {
        ModuleSchema {
            module: self.id.to_string(),
            label: self.label.to_string(),
            fields: self
                .fields
                .iter()
                .filter(|f| f.permission.is_none_or(can))
                .map(|f| FieldSchema {
                    id: f.id.to_string(),
                    label: f.label.to_string(),
                    kind: f.kind,
                    searchable: f.searchable,
                    filterable: f.filterable,
                    sortable: f.sortable,
                    operators: f.operators(),
                    options: f.options.as_ref().map(|o| o.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()),
                })
                .collect(),
            default_sort: self.default_sort.clone(),
            max_page_size: self.max_page_size,
            max_filter_depth: self.max_filter_depth,
            can_export: self.export_permission.is_some_and(can),
            metrics: self.metrics.iter().filter(|m| can(m.permission)).map(|m| MetricSchema { id: m.id.to_string(), label: m.label.to_string() }).collect(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Registry {
    modules: Vec<ModuleDef>,
}

impl Registry {
    pub fn new(modules: Vec<ModuleDef>) -> Self {
        Self { modules }
    }

    pub fn get(&self, id: &str) -> QueryResult<&ModuleDef> {
        self.modules.iter().find(|m| m.id == id).ok_or_else(|| QueryError::UnknownModule(id.to_string()))
    }

    pub fn modules(&self) -> &[ModuleDef] {
        &self.modules
    }
}
