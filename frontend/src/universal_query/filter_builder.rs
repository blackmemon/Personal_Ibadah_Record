//! The filter builder: edits a tree of groups (AND / OR, optionally NOT) holding rules or other groups.
//! The editable tree keeps values as text; `to_filter` turns it into the typed `FilterNode` for the
//! backend. The field catalogue comes from the backend schema, never from this file.

use shared::query::{FieldKind, FieldSchema, FilterNode, Group, Logic, Operator, Rule, Value};

/// A path of child indexes from the root group.
pub type Path = Vec<usize>;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Rule { field: String, op: Operator, value: String, value2: String },
    Group { logic: Logic, negated: bool, children: Vec<Node> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Builder {
    pub root: Node,
}

impl Default for Builder {
    fn default() -> Self {
        Self { root: Node::Group { logic: Logic::And, negated: false, children: vec![] } }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    AddRule(Path),
    AddGroup(Path),
    Remove(Path),
    SetLogic(Path, Logic),
    ToggleNot(Path),
    SetField(Path, String),
    SetOperator(Path, Operator),
    SetValue(Path, String),
    SetValue2(Path, String),
}

const MAX_DEPTH: usize = 3;

fn node_mut<'a>(root: &'a mut Node, path: &[usize]) -> Option<&'a mut Node> {
    let mut cur = root;
    for &i in path {
        match cur {
            Node::Group { children, .. } => cur = children.get_mut(i)?,
            Node::Rule { .. } => return None,
        }
    }
    Some(cur)
}

fn first_rule(fields: &[FieldSchema]) -> Node {
    let f = fields.iter().find(|f| f.filterable);
    match f {
        Some(f) => {
            Node::Rule { field: f.id.clone(), op: f.operators.first().copied().unwrap_or(Operator::Equals), value: default_value(f), value2: String::new() }
        }
        None => Node::Rule { field: String::new(), op: Operator::Equals, value: String::new(), value2: String::new() },
    }
}

fn default_value(f: &FieldSchema) -> String {
    match (f.kind, &f.options) {
        (FieldKind::Boolean, _) => "yes".into(),
        (FieldKind::Enumeration, Some(o)) => o.first().map(|(v, _)| v.clone()).unwrap_or_default(),
        _ => String::new(),
    }
}

impl Builder {
    pub fn apply(&mut self, e: Event, fields: &[FieldSchema]) {
        match e {
            Event::AddRule(p) => {
                if let Some(Node::Group { children, .. }) = node_mut(&mut self.root, &p) {
                    children.push(first_rule(fields));
                }
            }
            Event::AddGroup(p) => {
                if p.len() + 1 < MAX_DEPTH {
                    if let Some(Node::Group { children, .. }) = node_mut(&mut self.root, &p) {
                        children.push(Node::Group { logic: Logic::Or, negated: false, children: vec![first_rule(fields)] });
                    }
                }
            }
            Event::Remove(p) => {
                if let Some((last, parent)) = p.split_last() {
                    if let Some(Node::Group { children, .. }) = node_mut(&mut self.root, parent) {
                        if *last < children.len() {
                            children.remove(*last);
                        }
                    }
                }
            }
            Event::SetLogic(p, l) => {
                if let Some(Node::Group { logic, .. }) = node_mut(&mut self.root, &p) {
                    *logic = l;
                }
            }
            Event::ToggleNot(p) => {
                if let Some(Node::Group { negated, .. }) = node_mut(&mut self.root, &p) {
                    *negated = !*negated;
                }
            }
            Event::SetField(p, id) => {
                if let (Some(Node::Rule { field, op, value, value2 }), Some(f)) = (node_mut(&mut self.root, &p), fields.iter().find(|f| f.id == id)) {
                    *field = id;
                    *op = f.operators.first().copied().unwrap_or(Operator::Equals);
                    *value = default_value(f);
                    value2.clear();
                }
            }
            Event::SetOperator(p, o) => {
                if let Some(Node::Rule { op, .. }) = node_mut(&mut self.root, &p) {
                    *op = o;
                }
            }
            Event::SetValue(p, v) => {
                if let Some(Node::Rule { value, .. }) = node_mut(&mut self.root, &p) {
                    *value = v;
                }
            }
            Event::SetValue2(p, v) => {
                if let Some(Node::Rule { value2, .. }) = node_mut(&mut self.root, &p) {
                    *value2 = v;
                }
            }
        }
    }

    pub fn remove_top_level(&mut self, index: usize) {
        if let Node::Group { children, .. } = &mut self.root {
            if index < children.len() {
                children.remove(index);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        matches!(&self.root, Node::Group { children, .. } if children.is_empty())
    }

    /// The typed filter, or a message saying which value is wrong.
    pub fn to_filter(&self, fields: &[FieldSchema]) -> Result<Option<FilterNode>, String> {
        if self.is_empty() {
            return Ok(None);
        }
        convert(&self.root, fields).map(Some)
    }

    /// Rebuild the editable tree from a stored filter (when a saved query is run).
    pub fn from_filter(filter: Option<&FilterNode>) -> Self {
        match filter {
            None => Builder::default(),
            Some(f) => {
                let node = back(f);
                match node {
                    n @ Node::Group { .. } => Builder { root: n },
                    rule => Builder { root: Node::Group { logic: Logic::And, negated: false, children: vec![rule] } },
                }
            }
        }
    }
}

fn typed(kind: FieldKind, text: &str, label: &str) -> Result<Value, String> {
    let t = text.trim();
    let bad = |what: &str| format!("{label}: {what}");
    match kind {
        FieldKind::Boolean => match t.to_ascii_lowercase().as_str() {
            "yes" | "true" => Ok(Value::Bool(true)),
            "no" | "false" => Ok(Value::Bool(false)),
            _ => Err(bad("choose yes or no")),
        },
        FieldKind::Integer | FieldKind::Money => t.parse::<i64>().map(Value::Int).map_err(|_| bad("enter a whole number")),
        FieldKind::Decimal => t.parse::<f64>().map(|_| Value::Text(t.to_string())).map_err(|_| bad("enter a number")),
        FieldKind::Date => {
            chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").map(|_| Value::Text(t.to_string())).map_err(|_| bad("enter a date like 2026-11-28"))
        }
        _ => {
            if t.is_empty() {
                Err(bad("enter a value"))
            } else {
                Ok(Value::Text(t.to_string()))
            }
        }
    }
}

fn convert(node: &Node, fields: &[FieldSchema]) -> Result<FilterNode, String> {
    match node {
        Node::Group { logic, negated, children } => {
            Ok(FilterNode::Group(Group { logic: *logic, negated: *negated, children: children.iter().map(|c| convert(c, fields)).collect::<Result<_, _>>()? }))
        }
        Node::Rule { field, op, value, value2 } => {
            let f = fields.iter().find(|f| &f.id == field).ok_or_else(|| "Choose a field".to_string())?;
            let v = match op {
                Operator::IsNull | Operator::IsNotNull => Value::None,
                Operator::Between | Operator::DateRange => Value::Range(Box::new(typed(f.kind, value, &f.label)?), Box::new(typed(f.kind, value2, &f.label)?)),
                Operator::In | Operator::NotIn => {
                    Value::List(value.split(',').filter(|p| !p.trim().is_empty()).map(|p| typed(f.kind, p, &f.label)).collect::<Result<_, _>>()?)
                }
                _ => typed(f.kind, value, &f.label)?,
            };
            Ok(FilterNode::Rule(Rule { field: field.clone(), op: *op, value: v }))
        }
    }
}

fn text_of(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
        other => other.display(),
    }
}

fn back(f: &FilterNode) -> Node {
    match f {
        FilterNode::Group(g) => Node::Group { logic: g.logic, negated: g.negated, children: g.children.iter().map(back).collect() },
        FilterNode::Rule(r) => {
            let (value, value2) = match &r.value {
                Value::Range(a, b) => (text_of(a), text_of(b)),
                other => (text_of(other), String::new()),
            };
            Node::Rule { field: r.field.clone(), op: r.op, value, value2 }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields() -> Vec<FieldSchema> {
        let f = |id: &str, kind, ops: Vec<Operator>| FieldSchema {
            id: id.into(),
            label: id.to_uppercase(),
            kind,
            searchable: false,
            filterable: true,
            sortable: true,
            operators: ops,
            options: None,
        };
        vec![
            f("date", FieldKind::Date, vec![Operator::DateAfter, Operator::DateRange]),
            f("fajr", FieldKind::Boolean, vec![Operator::Equals]),
            f("completed", FieldKind::Integer, vec![Operator::GreaterThanOrEqual, Operator::In, Operator::Between]),
        ]
    }

    #[test]
    fn empty_builder_means_no_filter() {
        assert_eq!(Builder::default().to_filter(&fields()).unwrap(), None);
    }

    #[test]
    fn rules_groups_and_not_become_a_typed_tree() {
        let fs = fields();
        let mut b = Builder::default();
        b.apply(Event::AddRule(vec![]), &fs); // date after (empty value yet)
        b.apply(Event::SetValue(vec![0], "2026-01-01".into()), &fs);
        b.apply(Event::AddGroup(vec![]), &fs);
        b.apply(Event::SetField(vec![1, 0], "completed".into()), &fs);
        b.apply(Event::SetOperator(vec![1, 0], Operator::In), &fs);
        b.apply(Event::SetValue(vec![1, 0], "3, 4,5".into()), &fs);
        b.apply(Event::ToggleNot(vec![1]), &fs);
        let f = b.to_filter(&fs).unwrap().unwrap();
        assert_eq!(f.depth(), 2);
        let FilterNode::Group(root) = &f else { panic!() };
        assert_eq!(root.logic, Logic::And);
        let FilterNode::Group(inner) = &root.children[1] else { panic!() };
        assert!(inner.negated);
        match &inner.children[0] {
            FilterNode::Rule(r) => assert_eq!(r.value, Value::List(vec![Value::Int(3), Value::Int(4), Value::Int(5)])),
            _ => panic!(),
        }
    }

    #[test]
    fn wrong_values_are_reported_in_words() {
        let fs = fields();
        let mut b = Builder::default();
        b.apply(Event::AddRule(vec![]), &fs);
        assert!(b.to_filter(&fs).unwrap_err().contains("date like 2026-11-28"));
        b.apply(Event::SetField(vec![0], "completed".into()), &fs);
        b.apply(Event::SetValue(vec![0], "many".into()), &fs);
        assert!(b.to_filter(&fs).unwrap_err().contains("whole number"));
        b.apply(Event::SetOperator(vec![0], Operator::Between), &fs);
        b.apply(Event::SetValue(vec![0], "1".into()), &fs);
        assert!(b.to_filter(&fs).is_err(), "the second value is missing");
        b.apply(Event::SetValue2(vec![0], "4".into()), &fs);
        assert!(b.to_filter(&fs).is_ok());
    }

    #[test]
    fn nesting_is_limited_and_removal_works() {
        let fs = fields();
        let mut b = Builder::default();
        b.apply(Event::AddGroup(vec![]), &fs);
        b.apply(Event::AddGroup(vec![0]), &fs);
        b.apply(Event::AddGroup(vec![0, 1]), &fs); // too deep: ignored
        let f = b.root.clone();
        let depth = |n: &Node| -> usize {
            fn d(n: &Node) -> usize {
                match n {
                    Node::Rule { .. } => 0,
                    Node::Group { children, .. } => 1 + children.iter().map(d).max().unwrap_or(0),
                }
            }
            d(n)
        };
        assert!(depth(&f) <= MAX_DEPTH);
        b.apply(Event::Remove(vec![0]), &fs);
        assert!(b.is_empty());
    }

    #[test]
    fn a_stored_filter_round_trips_through_the_editor() {
        let fs = fields();
        let original = FilterNode::and(vec![
            FilterNode::rule("fajr", Operator::Equals, Value::Bool(true)),
            FilterNode::rule("completed", Operator::Between, Value::Range(Box::new(Value::Int(2)), Box::new(Value::Int(4)))),
        ]);
        let b = Builder::from_filter(Some(&original));
        assert_eq!(b.to_filter(&fs).unwrap().unwrap(), original);
        let single = FilterNode::rule("fajr", Operator::Equals, Value::Bool(false));
        assert_eq!(Builder::from_filter(Some(&single)).to_filter(&fs).unwrap().unwrap(), FilterNode::and(vec![single]));
    }
}
