//! The append-only audit log: filter by person, dates, event, record and result; export as CSV.

use iced::widget::{column, row};
use iced::{Alignment, Length, Task};
use serde_json::{Map, Value as Json};
use shared::query::{FilterNode, Operator};

use super::{all_of, day_bound, int_rule, text_rule};
use crate::components::alert::alert;
use crate::components::badge::{badge, Tone};
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::section_header::section_header;
use crate::components::select::select;
use crate::components::{Ctx, Element};
use crate::modules::{done, fail, Effect, Env};
use crate::services::api::ApiResult;
use crate::theme::space::Space;
use crate::universal_query::{self, export, grid, Msg as Uq, QueryPanel};

#[derive(Debug, Clone, PartialEq)]
pub struct ResultChoice(pub Option<&'static str>);

impl std::fmt::Display for ResultChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self.0 {
                None => "Any result",
                Some("ok") => "OK",
                Some("denied") => "Denied",
                _ => "Failed",
            }
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Which {
    User,
    From,
    To,
    Event,
    Record,
    Number,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Uq(Uq),
    Input(Which, String),
    Result(ResultChoice),
    Apply,
    Export,
    Exported(ApiResult<export::Outcome>),
    JobDone(ApiResult<String>),
}

pub struct State {
    pub panel: QueryPanel,
    pub user: String,
    pub from: String,
    pub to: String,
    pub event: String,
    pub record: String,
    pub number: String,
    pub result: Option<&'static str>,
    pub error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            panel: QueryPanel::new("audit_log", 25, false),
            user: String::new(),
            from: String::new(),
            to: String::new(),
            event: String::new(),
            record: String::new(),
            number: String::new(),
            result: None,
            error: None,
        }
    }
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        self.panel.start(env.api).map(Msg::Uq)
    }

    pub fn rebuild(&mut self) -> bool {
        let built = (|| -> Result<Vec<FilterNode>, String> {
            let mut rules: Vec<FilterNode> = vec![];
            rules.extend(text_rule("actor", Operator::Contains, &self.user));
            rules.extend(day_bound(&self.from, false)?);
            rules.extend(day_bound(&self.to, true)?);
            rules.extend(text_rule("event", Operator::Contains, &self.event));
            rules.extend(text_rule("record_type", Operator::Contains, &self.record));
            rules.extend(int_rule("record_id", &self.number)?);
            if let Some(r) = self.result {
                rules.extend(text_rule("result", Operator::Equals, r));
            }
            Ok(rules)
        })();
        match built {
            Ok(r) => {
                self.error = None;
                self.panel.base_filter = all_of(r);
                self.panel.page = 1;
                true
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Uq(m) => {
                if let Uq::Loaded(_, Err(f)) = &m {
                    fail(f, fx);
                }
                self.panel.update(m, env.api).map(Msg::Uq)
            }
            Msg::Input(w, t) => {
                match w {
                    Which::User => self.user = t,
                    Which::From => self.from = t,
                    Which::To => self.to = t,
                    Which::Event => self.event = t,
                    Which::Record => self.record = t,
                    Which::Number => self.number = t,
                }
                Task::none()
            }
            Msg::Result(r) => {
                self.result = r.0;
                self.update(Msg::Apply, env, fx)
            }
            Msg::Apply => {
                if self.rebuild() {
                    self.panel.update(Uq::Reload, env.api).map(Msg::Uq)
                } else {
                    Task::none()
                }
            }
            Msg::Export => {
                let (api, req) = (env.api.clone(), self.panel.request());
                Task::perform(export::request(api, "audit_log", req), Msg::Exported)
            }
            Msg::Exported(Ok(export::Outcome::Downloaded(n))) => {
                done(format!("Downloaded {n}."), fx);
                Task::none()
            }
            Msg::Exported(Ok(export::Outcome::Queued(job))) => Task::perform(export::finish_job(env.api.clone(), job), Msg::JobDone),
            Msg::Exported(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
            Msg::JobDone(r) => {
                match r {
                    Ok(n) => done(format!("Downloaded {n}."), fx),
                    Err(f) => fail(&f, fx),
                }
                Task::none()
            }
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let col = |f: Element<'a, Msg>| iced::widget::container(f).width(Length::FillPortion(1));
        let input = |id: &'static str, label: &'static str, hint: &'static str, value: &'a str, w: Which| {
            field(label, TextField::new(id, hint, value).on_input(move |t| Msg::Input(w, t)).on_submit(Msg::Apply).view(ctx)).view(ctx)
        };
        let result_options = vec![ResultChoice(None), ResultChoice(Some("ok")), ResultChoice(Some("denied")), ResultChoice(Some("failed"))];
        let row1 = row![
            col(input("al-user", "User", "Any", &self.user, Which::User)),
            col(input("al-from", "From", "2026-11-01", &self.from, Which::From)),
            col(input("al-to", "To", "2026-11-30", &self.to, Which::To))
        ]
        .spacing(Space::M.px(scale));
        let row2 = row![
            col(input("al-event", "Event", "login, backup…", &self.event, Which::Event)),
            col(input("al-record", "Record", "Any", &self.record, Which::Record)),
            col(input("al-number", "Record number", "Any", &self.number, Which::Number)),
            col(field("Result", select(ctx, result_options, Some(ResultChoice(self.result)), Msg::Result)).view(ctx)),
        ]
        .spacing(Space::M.px(scale));
        let mut filters =
            column![row1, row2, row![Button::primary("Filter").on_press(Msg::Apply).view(ctx)].align_y(Alignment::Center)].spacing(Space::M.px(scale));
        if let Some(e) = &self.error {
            filters = filters.push(alert(ctx, Tone::Error, e.clone()));
        }
        let controls = universal_query::controls(ctx, &self.panel, "al-search", vec![], Some(Msg::Export), Msg::Uq);
        let cell = |ctx: &Ctx, f: &shared::query::FieldSchema, r: &Map<String, Json>| -> Option<Element<'a, Msg>> {
            if f.id == "result" {
                let (text, tone) = match r.get("result").and_then(Json::as_str) {
                    Some("ok") => ("OK", Tone::Success),
                    Some("denied") => ("Denied", Tone::Warning),
                    _ => ("Failed", Tone::Error),
                };
                return Some(badge(ctx, text, tone));
            }
            None
        };
        let g = grid::grid(
            ctx,
            &self.panel,
            &["at", "actor", "role", "ip", "event", "result", "record_type", "record_id", "session_id", "detail"],
            Msg::Uq,
            &cell,
            None,
        );
        column![
            section_header(ctx, "Audit log", Some("Read-only. Sign-ins, denials and administrative actions."), None),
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
    fn every_filled_filter_becomes_a_rule() {
        let mut s = State::default();
        assert!(s.rebuild() && s.panel.base_filter.is_none());
        s.user = "sara".into();
        s.from = "2026-11-01".into();
        s.to = "2026-11-30".into();
        s.event = "login".into();
        s.number = "5".into();
        s.result = Some("failed");
        assert!(s.rebuild());
        match &s.panel.base_filter {
            Some(FilterNode::Group(g)) => assert_eq!(g.children.len(), 6),
            other => panic!("{other:?}"),
        }
        s.from = "soon".into();
        assert!(!s.rebuild() && s.error.is_some());
    }
}
