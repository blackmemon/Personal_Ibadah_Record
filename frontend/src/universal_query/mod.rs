//! The frontend half of the Universal Data Query Engine. Every list screen uses these parts:
//! no module builds its own search box, filter builder, grid, saved searches or export controls.
//! The field catalogue comes from the backend (`GET /query/{module}/schema`).

pub mod chips;
pub mod export;
pub mod filter_builder;
pub mod grid;
pub mod metrics;
pub mod saved;
pub mod search_bar;
pub mod state;

use iced::widget::{column, container, row, Space as Gap};
use iced::{Alignment, Length};
use serde_json::{Map, Value as Json};
use shared::query::{FieldKind, FieldSchema, Logic, Operator};

pub use state::{Msg, QueryPanel};

use crate::components::alert::alert;
use crate::components::badge::Tone;
use crate::components::button::Button;
use crate::components::card::inset;
use crate::components::input::TextField;
use crate::components::select::select;
use crate::components::toolbar::toolbar;
use crate::components::{Ctx, Element};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, Size, TextStyle};
use filter_builder::{Event, Node, Path};

fn path_push(p: &Path, i: usize) -> Path {
    let mut n = p.clone();
    n.push(i);
    n
}

fn operator_options(f: &FieldSchema) -> Vec<OpChoice> {
    f.operators.iter().map(|o| OpChoice(*o)).collect()
}

#[derive(Clone, PartialEq)]
struct OpChoice(Operator);

impl std::fmt::Display for OpChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.word())
    }
}

#[derive(Clone, PartialEq)]
struct FieldChoice(String, String);

impl std::fmt::Display for FieldChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.1)
    }
}

#[derive(Clone, PartialEq)]
struct Pick(String, String);

impl std::fmt::Display for Pick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.1)
    }
}

fn node_view<'a, M: Clone + 'static>(
    ctx: &Ctx,
    node: &'a Node,
    path: Path,
    fields: &'a [FieldSchema],
    wrap: impl Fn(Msg) -> M + Copy + 'static,
) -> Element<'a, M> {
    let scale = ctx.scale;
    let ev = move |e: Event| wrap(Msg::Builder(e));
    match node {
        Node::Group { logic, negated, children } => {
            let mut head = row![
                Button::secondary(if *logic == Logic::And { "All of these (AND)" } else { "Any of these (OR)" })
                    .on_press(ev(Event::SetLogic(path.clone(), if *logic == Logic::And { Logic::Or } else { Logic::And })))
                    .view(ctx),
                Button::ghost(if *negated { "NOT: on" } else { "NOT: off" }).on_press(ev(Event::ToggleNot(path.clone()))).view(ctx),
                Button::ghost("Add rule").icon(IconName::Plus).on_press(ev(Event::AddRule(path.clone()))).view(ctx),
                Button::ghost("Add group").on_press(ev(Event::AddGroup(path.clone()))).view(ctx),
            ]
            .spacing(Space::S.px(scale))
            .align_y(Alignment::Center);
            if !path.is_empty() {
                head = head.push(Button::icon_only(IconName::Trash).on_press(ev(Event::Remove(path.clone()))).view(ctx));
            }
            let mut col = column![head.wrap()].spacing(Space::S.px(scale));
            for (i, c) in children.iter().enumerate() {
                col = col.push(row![Gap::new().width(Space::M.px(scale)), node_view(ctx, c, path_push(&path, i), fields, wrap)]);
            }
            container(col).into()
        }
        Node::Rule { field, op, value, value2 } => {
            let def = fields.iter().find(|f| &f.id == field);
            let field_opts: Vec<FieldChoice> = fields.iter().filter(|f| f.filterable).map(|f| FieldChoice(f.id.clone(), f.label.clone())).collect();
            let selected = field_opts.iter().find(|c| &c.0 == field).cloned();
            let p1 = path.clone();
            let mut r = row![select(ctx, field_opts, selected, move |c: FieldChoice| ev(Event::SetField(p1.clone(), c.0)))]
                .spacing(Space::S.px(scale))
                .align_y(Alignment::Center);
            if let Some(d) = def {
                let ops = operator_options(d);
                let p2 = path.clone();
                r = r.push(select(ctx, ops, Some(OpChoice(*op)), move |c: OpChoice| ev(Event::SetOperator(p2.clone(), c.0))));
                if !matches!(op, Operator::IsNull | Operator::IsNotNull) {
                    let choices: Option<Vec<Pick>> = match (d.kind, &d.options) {
                        (FieldKind::Boolean, _) => Some(vec![Pick("yes".into(), "Yes".into()), Pick("no".into(), "No".into())]),
                        (FieldKind::Enumeration, Some(o)) if !matches!(op, Operator::In | Operator::NotIn) => {
                            Some(o.iter().map(|(v, l)| Pick(v.clone(), l.clone())).collect())
                        }
                        _ => None,
                    };
                    let p3 = path.clone();
                    match choices {
                        Some(list) => {
                            let cur = list.iter().find(|c| &c.0 == value).cloned();
                            r = r.push(select(ctx, list, cur, move |c: Pick| ev(Event::SetValue(p3.clone(), c.0))));
                        }
                        None => {
                            let id: &'static str =
                                Box::leak(format!("fb-{}", path.iter().map(|i| i.to_string()).collect::<Vec<_>>().join("-")).into_boxed_str());
                            r = r.push(
                                TextField::new(id, if matches!(op, Operator::In | Operator::NotIn) { "values, separated by commas" } else { "value" }, value)
                                    .on_input(move |t| ev(Event::SetValue(p3.clone(), t)))
                                    .view(ctx),
                            );
                            if matches!(op, Operator::Between | Operator::DateRange) {
                                let p4 = path.clone();
                                let id2: &'static str = Box::leak(format!("{id}b").into_boxed_str());
                                r = r.push(TextField::new(id2, "and", value2).on_input(move |t| ev(Event::SetValue2(p4.clone(), t))).view(ctx));
                            }
                        }
                    }
                }
            }
            r = r.push(Button::icon_only(IconName::Trash).on_press(ev(Event::Remove(path))).view(ctx));
            r.wrap().into()
        }
    }
}

/// Toolbar, filter builder, chips, saved queries and the failure banner. The grid goes below it.
pub fn controls<'a, M: Clone + 'static>(
    ctx: &Ctx,
    panel: &'a QueryPanel,
    search_id: &'static str,
    extra: Vec<Element<'a, M>>,
    can_export: Option<M>,
    wrap: impl Fn(Msg) -> M + Copy + 'static,
) -> Element<'a, M> {
    let scale = ctx.scale;
    let mut items: Vec<Element<'a, M>> = vec![container(search_bar::view(ctx, panel, search_id, wrap)).width(Length::Fixed(Size::Drawer.px(scale))).into()];
    items.push(Button::secondary("Filters").icon(IconName::Filter).on_press(wrap(Msg::ToggleFilters)).view(ctx));
    items.extend(extra);
    if let Some(m) = can_export {
        items.push(Button::secondary("Export CSV").icon(IconName::Download).on_press(m).view(ctx));
    }
    let mut col = column![toolbar(ctx, items)].spacing(Space::M.px(scale));
    if panel.filters_open {
        let fields = panel.fields();
        let mut b = column![styled("Filters", TextStyle::H3, scale).color(color::TEXT), node_view(ctx, &panel.builder.root, vec![], fields, wrap)]
            .spacing(Space::M.px(scale));
        if let Some(e) = &panel.filter_error {
            b = b.push(alert(ctx, Tone::Error, e.clone()));
        }
        let mut actions =
            row![Button::primary("Apply").on_press(wrap(Msg::ApplyFilters)).view(ctx), Button::secondary("Clear").on_press(wrap(Msg::ClearFilters)).view(ctx)]
                .spacing(Space::S.px(scale));
        actions = actions.push(Gap::new().width(Length::Fill));
        b = b.push(actions);
        col = col.push(inset(ctx, b));
    }
    if let Some(chips) = chips::view(ctx, &panel.builder, panel.fields(), wrap) {
        col = col.push(chips);
    }
    // saved searches and filters
    let mut saved = Vec::new();
    for q in &panel.saved {
        saved.push(Button::ghost(Box::leak(q.name.clone().into_boxed_str())).on_press(wrap(Msg::RunSaved(q.id))).view(ctx));
        saved.push(Button::icon_only(IconName::Trash).on_press(wrap(Msg::DeleteSaved(q.id))).view(ctx));
    }
    saved.push(
        TextField::new("save-query-name", "Name this search", &panel.save_name)
            .on_input(move |t| wrap(Msg::SaveNameInput(t)))
            .on_submit(wrap(Msg::SaveCurrent))
            .width(Length::Fixed(Size::CardMin.px(scale)))
            .view(ctx),
    );
    saved.push(Button::ghost("Save search").icon(IconName::Save).on_press_if(!panel.save_name.trim().is_empty(), wrap(Msg::SaveCurrent)).view(ctx));
    col = col.push(toolbar(ctx, saved));
    if let Some(f) = &panel.failure {
        col = col.push(alert(ctx, Tone::Error, f.message.clone()));
    }
    col.into()
}

pub fn text_of(row: &Map<String, Json>, key: &str) -> String {
    match row.get(key) {
        Some(Json::String(s)) => s.clone(),
        Some(Json::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}
