//! Filter trees to parameterised SQL. Fields and operators are checked against the registry;
//! user text only ever becomes a bound parameter.

use auth::Actor;
use database::Value as Sql;
use shared::query::{FieldKind, FilterNode, Group, Logic, Operator, Rule, Value};

use crate::error::{QueryError, QueryResult};
use crate::permissions::require_field;
use crate::registry::{FieldDef, ModuleDef};

pub const MAX_RULES: usize = 50;
pub const MAX_LIST: usize = 100;
pub const MAX_TEXT: usize = 500;

/// Numbered parameters shared by every part of one statement.
#[derive(Default, Debug)]
pub struct Params {
    pub values: Vec<Sql>,
}

impl Params {
    pub fn push(&mut self, v: Sql) -> String {
        self.values.push(v);
        format!("?{}", self.values.len())
    }
}

pub fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::Text(t) | Value::Decimal(t) => Some(t.clone()),
        Value::Int(i) => Some(i.to_string()),
        _ => None,
    }
}

fn valid_date(text: &str) -> bool {
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
}

/// One value converted for the field's kind.
pub fn to_sql(field: &FieldDef, v: &Value) -> QueryResult<Sql> {
    let bad = |m: &str| QueryError::invalid(field.id, m.to_string());
    match field.kind {
        FieldKind::Integer | FieldKind::Money => match v {
            Value::Int(i) => Ok(Sql::Integer(*i)),
            other => text_of(other).and_then(|t| t.trim().parse::<i64>().ok()).map(Sql::Integer).ok_or_else(|| bad("expects a whole number")),
        },
        FieldKind::Decimal => match v {
            Value::Int(i) => Ok(Sql::Real(*i as f64)),
            other => text_of(other).and_then(|t| t.trim().parse::<f64>().ok()).filter(|f| f.is_finite()).map(Sql::Real).ok_or_else(|| bad("expects a number")),
        },
        FieldKind::Boolean => match v {
            Value::Bool(b) => Ok(Sql::Integer(*b as i64)),
            _ => Err(bad("expects true or false")),
        },
        FieldKind::Date => match text_of(v) {
            Some(t) if valid_date(&t) => Ok(Sql::Text(t)),
            _ => Err(bad("expects a date like 2026-11-28")),
        },
        FieldKind::Timestamp | FieldKind::Text | FieldKind::Enumeration | FieldKind::Person => match text_of(v) {
            Some(t) if t.chars().count() <= MAX_TEXT => {
                if let (FieldKind::Enumeration, Some(opts)) = (field.kind, &field.options) {
                    if !opts.iter().any(|(value, _)| *value == t) {
                        return Err(bad("is not one of the allowed values"));
                    }
                }
                Ok(Sql::Text(t))
            }
            Some(_) => Err(bad("text is too long")),
            None => Err(bad("expects text")),
        },
    }
}

fn pair(v: &Value) -> Option<(&Value, &Value)> {
    match v {
        Value::Range(a, b) => Some((a, b)),
        Value::List(items) if items.len() == 2 => Some((&items[0], &items[1])),
        _ => None,
    }
}

fn rule_sql(actor: &Actor, module: &ModuleDef, r: &Rule, p: &mut Params) -> QueryResult<String> {
    let field = require_field(actor, module, &r.field)?;
    if !field.filterable {
        return Err(QueryError::invalid(field.id, "cannot be filtered"));
    }
    if !field.operators().contains(&r.op) {
        return Err(QueryError::invalid(field.id, format!("does not support \"{}\"", r.op.word())));
    }
    let e = format!("({})", field.sql);
    let text_like = |p: &mut Params, pattern: String| -> String { format!("{} ESCAPE '\\'", p.push(Sql::Text(pattern))) };
    Ok(match r.op {
        Operator::IsNull => format!("{e} IS NULL"),
        Operator::IsNotNull => format!("{e} IS NOT NULL"),
        Operator::Equals => {
            let v = p.push(to_sql(field, &r.value)?);
            if field.kind == FieldKind::Text {
                format!("{e} = {v} COLLATE NOCASE")
            } else {
                format!("{e} = {v}")
            }
        }
        Operator::NotEquals => {
            let v = p.push(to_sql(field, &r.value)?);
            format!("({e} IS NULL OR {e} != {v})")
        }
        Operator::GreaterThan | Operator::DateAfter => format!("{e} > {}", p.push(to_sql(field, &r.value)?)),
        Operator::GreaterThanOrEqual => format!("{e} >= {}", p.push(to_sql(field, &r.value)?)),
        Operator::LessThan | Operator::DateBefore => format!("{e} < {}", p.push(to_sql(field, &r.value)?)),
        Operator::LessThanOrEqual => format!("{e} <= {}", p.push(to_sql(field, &r.value)?)),
        Operator::Between | Operator::DateRange => {
            let (a, b) = pair(&r.value).ok_or_else(|| QueryError::invalid(field.id, "expects two values"))?;
            let (a, b) = (p.push(to_sql(field, a)?), p.push(to_sql(field, b)?));
            format!("{e} BETWEEN {a} AND {b}")
        }
        Operator::Contains | Operator::NotContains | Operator::StartsWith | Operator::EndsWith => {
            let t = text_of(&r.value).ok_or_else(|| QueryError::invalid(field.id, "expects text"))?;
            if t.chars().count() > MAX_TEXT {
                return Err(QueryError::invalid(field.id, "text is too long"));
            }
            let esc = escape_like(&t);
            match r.op {
                Operator::Contains => format!("{e} LIKE {}", text_like(p, format!("%{esc}%"))),
                Operator::NotContains => format!("({e} IS NULL OR {e} NOT LIKE {})", text_like(p, format!("%{esc}%"))),
                Operator::StartsWith => format!("{e} LIKE {}", text_like(p, format!("{esc}%"))),
                _ => format!("{e} LIKE {}", text_like(p, format!("%{esc}"))),
            }
        }
        Operator::In | Operator::NotIn => {
            let Value::List(items) = &r.value else {
                return Err(QueryError::invalid(field.id, "expects a list"));
            };
            if items.is_empty() || items.len() > MAX_LIST {
                return Err(QueryError::invalid(field.id, format!("needs 1 to {MAX_LIST} values")));
            }
            let marks: Vec<String> = items.iter().map(|i| to_sql(field, i).map(|v| p.push(v))).collect::<QueryResult<_>>()?;
            if r.op == Operator::In {
                format!("{e} IN ({})", marks.join(", "))
            } else {
                format!("({e} IS NULL OR {e} NOT IN ({}))", marks.join(", "))
            }
        }
    })
}

fn count_rules(node: &FilterNode) -> usize {
    match node {
        FilterNode::Rule(_) => 1,
        FilterNode::Group(g) => g.children.iter().map(count_rules).sum(),
    }
}

fn node_sql(actor: &Actor, module: &ModuleDef, node: &FilterNode, p: &mut Params) -> QueryResult<String> {
    match node {
        FilterNode::Rule(r) => rule_sql(actor, module, r, p),
        FilterNode::Group(Group { logic, negated, children }) => {
            let parts: Vec<String> = children.iter().map(|c| node_sql(actor, module, c, p)).collect::<QueryResult<_>>()?;
            let joined = if parts.is_empty() { "1 = 1".to_string() } else { parts.join(if *logic == Logic::And { " AND " } else { " OR " }) };
            Ok(if *negated { format!("NOT ({joined})") } else { format!("({joined})") })
        }
    }
}

/// SQL for a whole filter tree. Rejects trees that are too deep or too large.
pub fn build(actor: &Actor, module: &ModuleDef, node: &FilterNode, p: &mut Params) -> QueryResult<String> {
    if node.depth() > module.max_filter_depth {
        return Err(QueryError::invalid("filter", format!("groups can be nested at most {} deep", module.max_filter_depth)));
    }
    if count_rules(node) > MAX_RULES {
        return Err(QueryError::invalid("filter", format!("at most {MAX_RULES} rules")));
    }
    node_sql(actor, module, node, p)
}
