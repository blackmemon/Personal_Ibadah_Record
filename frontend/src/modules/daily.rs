//! Daily records: a month calendar with a day summary, and the full table (search, filters, sort,
//! pages, totals, saved searches, export) built on the shared query UI.

use chrono::{Datelike, NaiveDate};
use iced::widget::{column, row};
use iced::{Alignment, Length, Task};
use serde_json::{Map, Value as Json};
use shared::modules::prayers::{Prayer, PrayerRecord};
use shared::query::{FilterNode, Operator, PageRequest, QueryRequest, QueryResponse, SortKey, Value};

use super::add_day::record_of;
use super::{done, fail, Effect, Env};
use crate::components::badge::{badge, badge_with, Tone};
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::date_picker::{calendar, DatePicker, DayMark, Event as CalEvent};
use crate::components::dialog::dialog;
use crate::components::empty_state::empty_state;
use crate::components::menu::{menu, MenuItem};
use crate::components::section_header::section_header;
use crate::components::tabs::{tabs, Tab};
use crate::components::{Ctx, Element};
use crate::layouts::overlay_host::{Overlay, Placement};
use crate::services::api::{ApiResult, Opts};
use crate::services::browser;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};
use crate::universal_query::{self, export, grid, Msg as Uq, QueryPanel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab_ {
    Calendar,
    Table,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tab(Tab_),
    Calendar(CalEvent),
    Month(ApiResult<QueryResponse>),
    Uq(Uq),
    Add,
    Edit(NaiveDate),
    RowMenu(RowRef),
    CloseMenu,
    AskDelete(RowRef),
    CancelDelete,
    ConfirmDelete,
    Deleted(ApiResult<()>),
    Export,
    Exported(ApiResult<export::Outcome>),
    JobDone(ApiResult<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowRef {
    pub id: i64,
    pub version: i64,
    pub date: NaiveDate,
}

pub struct State {
    pub tab: Tab_,
    pub picker: DatePicker,
    pub selected: NaiveDate,
    pub month_rows: Vec<PrayerRecord>,
    pub panel: QueryPanel,
    pub menu: Option<RowRef>,
    pub confirm: Option<RowRef>,
    pub exporting: bool,
}

fn month_filter(p: &DatePicker) -> FilterNode {
    let first = NaiveDate::from_ymd_opt(p.year, p.month, 1).unwrap_or_default();
    let (ny, nm) = shared::modules::calendar::shift_month(p.year, p.month, 1);
    let last = NaiveDate::from_ymd_opt(ny, nm, 1).and_then(|d| d.pred_opt()).unwrap_or(first);
    FilterNode::rule("date", Operator::DateRange, Value::Range(Box::new(Value::Text(first.to_string())), Box::new(Value::Text(last.to_string()))))
}

impl State {
    pub fn new(today: NaiveDate) -> Self {
        Self {
            tab: Tab_::Calendar,
            picker: DatePicker::showing(today),
            selected: today,
            month_rows: vec![],
            panel: QueryPanel::new("prayers", 25, true),
            menu: None,
            confirm: None,
            exporting: false,
        }
    }

    fn load_month(&self, env: &Env) -> Task<Msg> {
        let api = env.api.clone();
        let req = QueryRequest {
            filter: Some(month_filter(&self.picker)),
            sort: vec![SortKey { field: "date".into(), descending: false }],
            page: PageRequest::Offset { page: 1, size: 31 },
            ..QueryRequest::default()
        };
        Task::perform(async move { api.post::<_, QueryResponse>("/query/prayers", &req, Opts::default()).await }, Msg::Month)
    }

    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        Task::batch([self.load_month(env), self.panel.start(env.api).map(Msg::Uq)])
    }

    fn reload(&mut self, env: &Env) -> Task<Msg> {
        Task::batch([self.load_month(env), self.panel.update(Uq::Reload, env.api).map(Msg::Uq)])
    }

    pub fn record_on(&self, d: NaiveDate) -> Option<&PrayerRecord> {
        self.month_rows.iter().find(|r| r.date == d)
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Tab(t) => {
                self.tab = t;
                Task::none()
            }
            Msg::Calendar(e) => {
                let before = (self.picker.year, self.picker.month);
                if let Some(d) = self.picker.update(e, env.today) {
                    self.selected = d;
                }
                if (self.picker.year, self.picker.month) != before {
                    self.load_month(env)
                } else {
                    Task::none()
                }
            }
            Msg::Month(Ok(r)) => {
                self.month_rows = r.rows.iter().filter_map(record_of).collect();
                Task::none()
            }
            Msg::Month(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
            Msg::Uq(m) => self.panel.update(m, env.api).map(Msg::Uq),
            Msg::Add => {
                fx.push(Effect::EditDay(self.selected));
                Task::none()
            }
            Msg::Edit(d) => {
                self.menu = None;
                fx.push(Effect::EditDay(d));
                Task::none()
            }
            Msg::RowMenu(r) => {
                self.menu = Some(r);
                Task::none()
            }
            Msg::CloseMenu => {
                self.menu = None;
                Task::none()
            }
            Msg::AskDelete(r) => {
                self.menu = None;
                self.confirm = Some(r);
                Task::none()
            }
            Msg::CancelDelete => {
                self.confirm = None;
                Task::none()
            }
            Msg::ConfirmDelete => {
                let Some(r) = self.confirm.take() else { return Task::none() };
                let api = env.api.clone();
                Task::perform(async move { api.delete(&format!("/prayer-records/{}", r.id), Opts::if_match(r.version)).await }, Msg::Deleted)
            }
            Msg::Deleted(Ok(())) => {
                done("The day was deleted.", fx);
                self.reload(env)
            }
            Msg::Deleted(Err(f)) => {
                if f.is_stale() {
                    fx.push(Effect::Toast(Tone::Warning, "That day was changed somewhere else. The list has been reloaded.".into()));
                    return self.reload(env);
                }
                fail(&f, fx);
                Task::none()
            }
            Msg::Export => {
                self.exporting = true;
                let (api, req) = (env.api.clone(), self.panel.request());
                Task::perform(export::request(api, "prayers", req), Msg::Exported)
            }
            Msg::Exported(Ok(export::Outcome::Downloaded(name))) => {
                self.exporting = false;
                done(format!("Downloaded {name}."), fx);
                Task::none()
            }
            Msg::Exported(Ok(export::Outcome::Queued(job))) => {
                fx.push(Effect::Toast(Tone::Info, "The export is large, so it runs in the background. It will download when ready.".into()));
                Task::perform(export::finish_job(env.api.clone(), job), Msg::JobDone)
            }
            Msg::Exported(Err(f)) => {
                self.exporting = false;
                fail(&f, fx);
                Task::none()
            }
            Msg::JobDone(r) => {
                self.exporting = false;
                match r {
                    Ok(name) => done(format!("Downloaded {name}."), fx),
                    Err(f) => fail(&f, fx),
                }
                Task::none()
            }
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx, env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let t = tabs(
            ctx,
            vec![
                Tab { label: "Calendar", count: None, message: Msg::Tab(Tab_::Calendar) },
                Tab { label: "Table", count: Some(self.panel.total()), message: Msg::Tab(Tab_::Table) },
            ],
            if self.tab == Tab_::Calendar { 0 } else { 1 },
        );
        let head = section_header(
            ctx,
            "Daily records",
            Some("Your prayers, day by day."),
            Some(Button::primary("Add a day").icon(IconName::Plus).on_press(Msg::Add).view(ctx)),
        );
        let body: Element<'a, Msg> = match self.tab {
            Tab_::Calendar => self.calendar_view(ctx, env),
            Tab_::Table => self.table_view(ctx),
        };
        column![head, t, body].spacing(Space::L.px(scale)).into()
    }

    fn calendar_view<'a>(&'a self, ctx: &Ctx, env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let rows = &self.month_rows;
        let mark = move |d: NaiveDate| {
            rows.iter().find(|r| r.date == d).map(|r| DayMark {
                text: format!("{}/5", r.count()),
                tone: if r.is_complete() {
                    Tone::Success
                } else if r.count() == 0 {
                    Tone::Neutral
                } else {
                    Tone::Warning
                },
            })
        };
        let cal = calendar(ctx, &self.picker, env.settings.week_starts_on, Some(self.selected), &mark, Msg::Calendar);
        let summary: Element<'a, Msg> = match self.record_on(self.selected) {
            Some(r) => {
                let mut flags = row![].spacing(Space::S.px(scale));
                for p in Prayer::ALL {
                    flags = flags.push(badge_with(
                        ctx,
                        p.name(),
                        if r.done(p) { Tone::Success } else { Tone::Neutral },
                        Some(if r.done(p) { IconName::Check } else { IconName::Close }),
                    ));
                }
                let mut col = column![
                    styled(browser::long_date(r.date), TextStyle::H3, scale).color(color::TEXT),
                    flags.wrap(),
                    styled(format!("{} of 5 prayers completed", r.count()), TextStyle::Body, scale).color(color::TEXT)
                ]
                .spacing(Space::S.px(scale));
                if let Some(n) = &r.notes {
                    col = col.push(styled(n.clone(), TextStyle::Body, scale).color(color::TEXT_MUTED));
                }
                col.push(Button::secondary("Edit this day").icon(IconName::Edit).on_press(Msg::Edit(r.date)).view(ctx)).into()
            }
            None => empty_state(
                ctx,
                IconName::Calendar,
                &format!("No record for {}", browser::short_date(self.selected)),
                "Add the day to start tracking it.",
                Some(Button::primary("Add this day").icon(IconName::Plus).on_press(Msg::Add).view(ctx)),
            ),
        };
        let _ = (Datelike::year(&self.selected), Alignment::Start, Length::Fill);
        column![card(ctx, cal), card(ctx, summary)].spacing(Space::L.px(scale)).into()
    }

    fn table_view<'a>(&'a self, ctx: &Ctx) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let can_export = (!self.exporting).then_some(Msg::Export);
        let controls = universal_query::controls(ctx, &self.panel, "daily-search", vec![], can_export, Msg::Uq);
        let cell = |ctx: &Ctx, f: &shared::query::FieldSchema, r: &Map<String, Json>| -> Option<Element<'a, Msg>> {
            let b = r.get(&f.id).and_then(Json::as_bool);
            match (Prayer::from_key(&f.id), b) {
                (Some(_), Some(v)) => Some(if v { badge(ctx, "Done", Tone::Success) } else { badge_with(ctx, "Missed", Tone::Neutral, Some(IconName::Close)) }),
                _ => None,
            }
        };
        let action = |r: &Map<String, Json>| -> Msg {
            let date = r.get("date").and_then(Json::as_str).and_then(|s| s.parse().ok()).unwrap_or_default();
            Msg::RowMenu(RowRef {
                id: r.get("id").and_then(Json::as_i64).unwrap_or(0),
                version: r.get("row_version").and_then(Json::as_i64).unwrap_or(0),
                date,
            })
        };
        let g = grid::grid(ctx, &self.panel, &["date", "fajr", "dhuhr", "asr", "maghrib", "isha", "completed", "notes"], Msg::Uq, &cell, Some(&action));
        column![card(ctx, controls), card(ctx, g)].spacing(Space::L.px(scale)).into()
    }

    pub fn overlay<'a>(&'a self, ctx: &Ctx) -> Option<Overlay<'a, Msg>> {
        let ctx = *ctx;
        if let Some(r) = self.menu.clone() {
            return Some(Overlay::new(Placement::Center, Msg::CloseMenu, move || {
                column![
                    iced::widget::container(styled(browser::long_date(r.date), TextStyle::H3, ctx.scale).color(color::TEXT_ON_DARK))
                        .padding(crate::theme::space::pad(Space::S, ctx.scale)),
                    menu(
                        &ctx,
                        vec![
                            MenuItem::new("Edit", IconName::Edit, Msg::Edit(r.date)),
                            MenuItem::new("Delete", IconName::Trash, Msg::AskDelete(r.clone())).danger(),
                            MenuItem::new("Close", IconName::Close, Msg::CloseMenu)
                        ]
                    ),
                ]
                .into()
            }));
        }
        let r = self.confirm.clone()?;
        Some(Overlay::new(Placement::Center, Msg::CancelDelete, move || {
            dialog(
                &ctx,
                "Delete this day?",
                styled(format!("The record for {} will be removed. This cannot be undone.", browser::short_date(r.date)), TextStyle::Body, ctx.scale)
                    .color(color::TEXT),
                vec![Button::secondary("Keep it").on_press(Msg::CancelDelete).view(&ctx), Button::danger("Delete").on_press(Msg::ConfirmDelete).view(&ctx)],
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_month_filter_spans_the_whole_month() {
        let p = DatePicker { year: 2028, month: 2 };
        match month_filter(&p) {
            FilterNode::Rule(r) => assert_eq!(r.value, Value::Range(Box::new(Value::Text("2028-02-01".into())), Box::new(Value::Text("2028-02-29".into())))),
            _ => panic!(),
        }
        let dec = DatePicker { year: 2026, month: 12 };
        match month_filter(&dec) {
            FilterNode::Rule(r) => assert_eq!(r.value, Value::Range(Box::new(Value::Text("2026-12-01".into())), Box::new(Value::Text("2026-12-31".into())))),
            _ => panic!(),
        }
    }
}
