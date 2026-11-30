//! The administrator area: people, roles, security facts, change log, audit log and backups.
//! Administrators never see members' records; the server enforces that for every call.

pub mod audit_log;
pub mod backups;
pub mod change_log;
pub mod people;
pub mod roles;
pub mod security;

use shared::query::{FilterNode, Operator, Value};

/// A text rule when the field is not empty.
pub fn text_rule(field: &str, op: Operator, text: &str) -> Option<FilterNode> {
    let t = text.trim();
    (!t.is_empty()).then(|| FilterNode::rule(field, op, Value::Text(t.to_string())))
}

pub fn int_rule(field: &str, text: &str) -> Result<Option<FilterNode>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<i64>().map(|n| Some(FilterNode::rule(field, Operator::Equals, Value::Int(n)))).map_err(|_| "Record number must be a whole number.".to_string())
}

pub fn all_of(rules: Vec<FilterNode>) -> Option<FilterNode> {
    match rules.len() {
        0 => None,
        1 => rules.into_iter().next(),
        _ => Some(FilterNode::and(rules)),
    }
}

/// `YYYY-MM-DD` start or end of a day as a timestamp bound.
pub fn day_bound(text: &str, end: bool) -> Result<Option<FilterNode>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|_| "Enter dates like 2026-11-28.".to_string())?;
    Ok(Some(if end {
        FilterNode::rule("at", Operator::LessThan, Value::Text(format!("{t}T99")))
    } else {
        FilterNode::rule("at", Operator::GreaterThanOrEqual, Value::Text(t.to_string()))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_are_built_only_from_filled_fields() {
        assert!(text_rule("event", Operator::Equals, "  ").is_none());
        assert!(text_rule("event", Operator::Equals, "login").is_some());
        assert_eq!(int_rule("record_id", ""), Ok(None));
        assert!(int_rule("record_id", "x").is_err());
        assert!(matches!(int_rule("record_id", " 12 "), Ok(Some(FilterNode::Rule(_)))));
        assert!(all_of(vec![]).is_none());
        assert!(matches!(all_of(vec![FilterNode::rule("a", Operator::Equals, Value::Int(1))]), Some(FilterNode::Rule(_))));
        assert!(matches!(
            all_of(vec![FilterNode::rule("a", Operator::Equals, Value::Int(1)), FilterNode::rule("b", Operator::Equals, Value::Int(2))]),
            Some(FilterNode::Group(_))
        ));
    }

    #[test]
    fn day_bounds_cover_the_whole_day() {
        assert_eq!(day_bound("", false), Ok(None));
        assert!(day_bound("tomorrow", false).is_err());
        match day_bound("2026-11-28", true).unwrap().unwrap() {
            FilterNode::Rule(r) => assert_eq!(r.value, Value::Text("2026-11-28T99".into()), "any time on that day sorts before this bound"),
            _ => panic!(),
        }
    }
}
