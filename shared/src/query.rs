//! Universal Data Query Engine contracts (architecture/universal-data-query-engine.md).
//! The mapping from a field id to a storage column is NOT here: it lives in the backend registry.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueryRequest {
    #[serde(default)]
    pub search: Option<SearchTerm>,
    #[serde(default)]
    pub filter: Option<FilterNode>,
    #[serde(default)]
    pub sort: Vec<SortKey>,
    #[serde(default)]
    pub page: PageRequest,
    /// Field ids from the schema; `None` means the module's default display fields.
    #[serde(default)]
    pub columns: Option<Vec<String>>,
    /// Ask for the totals row (computed over the whole filtered result).
    #[serde(default)]
    pub totals: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchTerm {
    pub text: String,
    pub mode: SearchMode,
    #[serde(default)]
    pub fields: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchMode {
    Exact,
    Prefix,
    Substring,
    Fuzzy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FilterNode {
    Rule(Rule),
    Group(Group),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub logic: Logic,
    #[serde(default)]
    pub negated: bool,
    pub children: Vec<FilterNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Logic {
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub field: String,
    pub op: Operator,
    #[serde(default = "default_value")]
    pub value: Value,
}

fn default_value() -> Value {
    Value::None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Operator {
    Equals,
    NotEquals,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    GreaterThan,
    GreaterThanOrEqual,
    LessThan,
    LessThanOrEqual,
    Between,
    In,
    NotIn,
    IsNull,
    IsNotNull,
    DateBefore,
    DateAfter,
    DateRange,
}

impl Operator {
    /// Short wording used in chips and the expression read-out.
    pub fn word(self) -> &'static str {
        match self {
            Operator::Equals => "is",
            Operator::NotEquals => "is not",
            Operator::Contains => "contains",
            Operator::NotContains => "does not contain",
            Operator::StartsWith => "starts with",
            Operator::EndsWith => "ends with",
            Operator::GreaterThan => "is more than",
            Operator::GreaterThanOrEqual => "is at least",
            Operator::LessThan => "is less than",
            Operator::LessThanOrEqual => "is at most",
            Operator::Between => "is between",
            Operator::In => "is one of",
            Operator::NotIn => "is none of",
            Operator::IsNull => "is empty",
            Operator::IsNotNull => "is not empty",
            Operator::DateBefore => "is before",
            Operator::DateAfter => "is after",
            Operator::DateRange => "is in the range",
        }
    }
}

/// `Text` comes before `Decimal` on purpose: with an untagged enum the first matching variant wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Text(String),
    Decimal(String),
    List(Vec<Value>),
    Range(Box<Value>, Box<Value>),
}

impl Value {
    pub fn display(&self) -> String {
        match self {
            Value::None => String::new(),
            Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
            Value::Int(i) => i.to_string(),
            Value::Text(t) | Value::Decimal(t) => t.clone(),
            Value::List(items) => items.iter().map(Value::display).collect::<Vec<_>>().join(", "),
            Value::Range(a, b) => format!("{} and {}", a.display(), b.display()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortKey {
    pub field: String,
    #[serde(default)]
    pub descending: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum PageRequest {
    Cursor { after: Option<String>, size: u32 },
    Offset { page: u32, size: u32 },
}

impl Default for PageRequest {
    fn default() -> Self {
        PageRequest::Offset { page: 1, size: 25 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Integer,
    Decimal,
    Money,
    Date,
    Timestamp,
    Boolean,
    Enumeration,
    Person,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldSchema {
    pub id: String,
    pub label: String,
    pub kind: FieldKind,
    pub searchable: bool,
    pub filterable: bool,
    pub sortable: bool,
    pub operators: Vec<Operator>,
    /// Enumerations: `(value, label)`.
    pub options: Option<Vec<(String, String)>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricSchema {
    pub id: String,
    pub label: String,
}

/// What the browser may know about a module (never column names).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleSchema {
    pub module: String,
    pub label: String,
    pub fields: Vec<FieldSchema>,
    pub default_sort: Vec<SortKey>,
    pub max_page_size: u32,
    pub max_filter_depth: u32,
    pub can_export: bool,
    pub metrics: Vec<MetricSchema>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueryResponse {
    /// Only permitted fields, plus `id` and `row_version`.
    pub rows: Vec<serde_json::Map<String, serde_json::Value>>,
    pub next_cursor: Option<String>,
    pub prev_cursor: Option<String>,
    pub total: Option<u64>,
    pub totals: Option<serde_json::Map<String, serde_json::Value>>,
    pub took_ms: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetricsRequest {
    pub metrics: Vec<String>,
    #[serde(default)]
    pub filter: Option<FilterNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricsResponse {
    pub values: serde_json::Map<String, serde_json::Value>,
}

impl MetricsResponse {
    pub fn get<T: serde::de::DeserializeOwned>(&self, id: &str) -> Option<T> {
        self.values.get(id).and_then(|v| serde_json::from_value(v.clone()).ok())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedQuery {
    pub id: i64,
    pub module: String,
    pub name: String,
    pub request: serde_json::Value,
    pub created_at: String,
    pub row_version: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedQueryInput {
    pub name: String,
    pub request: QueryRequest,
}

/// Human readable form of a filter tree (chips and the expression read-out).
pub fn describe(node: &FilterNode, schema: &[FieldSchema]) -> String {
    match node {
        FilterNode::Rule(r) => {
            let label = schema.iter().find(|f| f.id == r.field).map(|f| f.label.as_str()).unwrap_or(&r.field);
            let value = r.value.display();
            if value.is_empty() {
                format!("{label} {}", r.op.word())
            } else {
                format!("{label} {} {value}", r.op.word())
            }
        }
        FilterNode::Group(g) => {
            let parts: Vec<String> = g
                .children
                .iter()
                .map(|c| match c {
                    FilterNode::Group(_) => format!("({})", describe(c, schema)),
                    _ => describe(c, schema),
                })
                .collect();
            let joined = parts.join(if g.logic == Logic::And { " AND " } else { " OR " });
            if g.negated {
                format!("NOT ({joined})")
            } else {
                joined
            }
        }
    }
}

impl FilterNode {
    pub fn rule(field: &str, op: Operator, value: Value) -> FilterNode {
        FilterNode::Rule(Rule { field: field.to_string(), op, value })
    }

    pub fn and(children: Vec<FilterNode>) -> FilterNode {
        FilterNode::Group(Group { logic: Logic::And, negated: false, children })
    }

    pub fn or(children: Vec<FilterNode>) -> FilterNode {
        FilterNode::Group(Group { logic: Logic::Or, negated: false, children })
    }

    pub fn negate(self) -> FilterNode {
        FilterNode::Group(Group { logic: Logic::And, negated: true, children: vec![self] })
    }

    /// Nesting depth (a rule is 0, a group is 1 + deepest child).
    pub fn depth(&self) -> u32 {
        match self {
            FilterNode::Rule(_) => 0,
            FilterNode::Group(g) => 1 + g.children.iter().map(FilterNode::depth).max().unwrap_or(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema() -> Vec<FieldSchema> {
        vec![FieldSchema {
            id: "date".into(),
            label: "Date".into(),
            kind: FieldKind::Date,
            searchable: false,
            filterable: true,
            sortable: true,
            operators: vec![Operator::DateAfter],
            options: None,
        }]
    }

    #[test]
    fn describe_reads_like_a_sentence() {
        let f = FilterNode::and(vec![
            FilterNode::rule("date", Operator::DateAfter, Value::Text("2026-01-01".into())),
            FilterNode::or(vec![FilterNode::rule("fajr", Operator::Equals, Value::Bool(true))]).negate(),
        ]);
        assert_eq!(describe(&f, &schema()), "Date is after 2026-01-01 AND (NOT ((fajr is yes)))");
        assert_eq!(f.depth(), 3);
    }

    #[test]
    fn untagged_values_round_trip() {
        for v in [Value::None, Value::Bool(true), Value::Int(5), Value::Text("x".into()), Value::List(vec![Value::Int(1), Value::Int(2)])] {
            let json = serde_json::to_string(&v).unwrap();
            assert_eq!(serde_json::from_str::<Value>(&json).unwrap(), v, "{json}");
        }
    }

    #[test]
    fn requests_reject_unknown_fields() {
        assert!(serde_json::from_str::<QueryRequest>(r#"{"sql":"drop table x"}"#).is_err());
        let ok: QueryRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(ok.page, PageRequest::Offset { page: 1, size: 25 });
    }

    #[test]
    fn filter_json_shape() {
        let json = r#"{"type":"group","logic":"and","children":[{"type":"rule","field":"fajr","op":"EQUALS","value":true}]}"#;
        let node: FilterNode = serde_json::from_str(json).unwrap();
        assert_eq!(node.depth(), 1);
    }
}
