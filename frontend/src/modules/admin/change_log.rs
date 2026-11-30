//! What changed, when, by whom: old and new values. Notes and amounts are masked by the server.

use iced::widget::{column, row};
use iced::Task;
use serde_json::{Map, Value as Json};
use shared::query::{FilterNode, Operator};

use super::{all_of, int_rule, text_rule};
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::section_header::section_header;
use crate::components::select::select;
use crate::components::{Ctx, Element};
use crate::modules::{fail, Effect, Env};
use crate::theme::space::Space;
use crate::universal_query::{self, grid, Msg as Uq, QueryPanel};

#[derive(Debug, Clone, PartialEq)]
pub struct TypeChoice(pub Option<(&'static str, &'static str)>);

impl std::fmt::Display for TypeChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.map(|(_, l)| l).unwrap_or("All records"))
    }
}

const TYPES: [(&str, &str); 4] = [("prayer_record", "Daily record"), ("sadaqah_record", "Sadaqah month"), ("user", "Person"), ("settings", "Settings")];

#[derive(Debug, Clone)]
pub enum Msg {
    Uq(Uq),
    Type(TypeChoice),
    Number(String),
    Apply,
}

pub struct State {
    pub panel: QueryPanel,
    pub record_type: Option<&'static str>,
    pub number: String,
    pub error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self { panel: QueryPanel::new("change_log", 25, false), record_type: None, number: String::new(), error: None }
    }
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        self.panel.start(env.api).map(Msg::Uq)
    }

    fn rebuild(&mut self) -> bool {
        let mut rules: Vec<FilterNode> = vec![];
        if let Some(t) = self.record_type {
            rules.extend(text_rule("record_type", Operator::Equals, t));
        }
        match int_rule("record_id", &self.number) {
            Ok(r) => rules.extend(r),
            Err(e) => {
                self.error = Some(e);
                return false;
            }
        }
        self.error = None;
        self.panel.base_filter = all_of(rules);
        self.panel.page = 1;
        true
    }

    pub fn update(&mut self, msg: Msg, env: &Env, _fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Uq(m) => {
                if let Uq::Loaded(_, Err(f)) = &m {
                    fail(f, _fx);
                }
                self.panel.update(m, env.api).map(Msg::Uq)
            }
            Msg::Type(c) => {
                self.record_type = c.0.map(|(v, _)| v);
                if self.rebuild() {
                    self.panel.update(Uq::Reload, env.api).map(Msg::Uq)
                } else {
                    Task::none()
                }
            }
            Msg::Number(n) => {
                self.number = n;
                Task::none()
            }
            Msg::Apply => {
                if self.rebuild() {
                    self.panel.update(Uq::Reload, env.api).map(Msg::Uq)
                } else {
                    Task::none()
                }
            }
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let mut options = vec![TypeChoice(None)];
        options.extend(TYPES.iter().map(|t| TypeChoice(Some(*t))));
        let current = options.iter().find(|o| o.0.map(|(v, _)| v) == self.record_type).cloned();
        let filters = row![
            iced::widget::column![field("Record", select(ctx, options, current, Msg::Type)).view(ctx)].width(iced::Length::FillPortion(1)),
            iced::widget::column![field(
                "Record number",
                TextField::new("cl-number", "Any", &self.number).on_input(Msg::Number).on_submit(Msg::Apply).view(ctx)
            )
            .error(self.error.clone())
            .view(ctx)]
            .width(iced::Length::FillPortion(1)),
            iced::widget::column![
                iced::widget::Space::new().height(iced::Length::Fixed(Space::L.px(scale))),
                Button::primary("Filter").on_press(Msg::Apply).view(ctx)
            ],
        ]
        .spacing(Space::M.px(scale))
        .align_y(iced::Alignment::End);
        let controls = universal_query::controls(ctx, &self.panel, "cl-search", vec![], None, Msg::Uq);
        let cell = |_: &Ctx, _: &shared::query::FieldSchema, _: &Map<String, Json>| -> Option<Element<'a, Msg>> { None };
        let g = grid::grid(ctx, &self.panel, &["at", "record_type", "record_id", "actor", "action", "field", "old_value", "new_value"], Msg::Uq, &cell, None);
        column![
            section_header(ctx, "Change log", Some("Every change to a record: who, what, old and new value."), None),
            card(ctx, filters),
            card(ctx, controls),
            card(ctx, g)
        ]
        .spacing(Space::L.px(scale))
        .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_combine_type_and_number() {
        let mut s = State { record_type: Some("user"), number: "7".into(), ..State::default() };
        assert!(s.rebuild());
        match &s.panel.base_filter {
            Some(FilterNode::Group(g)) => assert_eq!(g.children.len(), 2),
            other => panic!("{other:?}"),
        }
        s.number = "x".into();
        assert!(!s.rebuild() && s.error.is_some());
        s.number.clear();
        s.record_type = None;
        assert!(s.rebuild() && s.panel.base_filter.is_none());
    }
}
