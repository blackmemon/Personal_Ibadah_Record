//! The monthly sadaqah plan: summary numbers from the backend, a month list on the shared query UI,
//! and a side drawer to add or edit a month.

use chrono::NaiveDate;
use iced::widget::{column, row};
use iced::{Alignment, Length, Task};
use serde_json::{Map, Value as Json};
use shared::format::format_money;
use shared::modules::dashboard::{metric, SadaqahSummary};
use shared::modules::sadaqah::{SadaqahInput, SadaqahRecord};
use shared::query::MetricsResponse;

use super::{done, fail, Effect, Env};
use crate::components::alert::alert;
use crate::components::badge::{badge, Tone};
use crate::components::button::Button;
use crate::components::card::{card, kpi_card};
use crate::components::dialog::dialog;
use crate::components::drawer::drawer;
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::menu::{menu, MenuItem};
use crate::components::section_header::section_header;
use crate::components::{Ctx, Element};
use crate::layouts::overlay_host::{Overlay, Placement};
use crate::services::api::{ApiResult, Failure, Opts};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};
use crate::universal_query::{self, export, grid, metrics, Msg as Uq, QueryPanel};

#[derive(Debug, Clone, Default)]
pub struct Form {
    pub id: Option<i64>,
    pub version: i64,
    pub month: String,
    pub salary: String,
    pub rate_percent: String,
    pub planned: String,
    pub payment_date: String,
    pub notes: String,
    pub saving: bool,
    pub failure: Option<Failure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Month,
    Salary,
    Rate,
    Planned,
    Payment,
    Notes,
}

#[derive(Debug, Clone)]
pub struct RowRef {
    pub id: i64,
    pub month: String,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Uq(Uq),
    Summary(ApiResult<MetricsResponse>),
    New,
    Menu(RowRef),
    CloseMenu,
    Edit(i64),
    Opened(ApiResult<SadaqahRecord>),
    CloseDrawer,
    Input(Field, String),
    FillPlanned,
    Save,
    Saved(ApiResult<SadaqahRecord>),
    AskDelete(RowRef),
    CancelDelete,
    ConfirmDelete,
    Deleted(ApiResult<()>),
    Export,
    Exported(ApiResult<export::Outcome>),
    JobDone(ApiResult<String>),
}

pub struct State {
    pub panel: QueryPanel,
    pub summary: Option<SadaqahSummary>,
    pub form: Option<Form>,
    pub menu: Option<RowRef>,
    pub confirm: Option<(RowRef, i64)>,
}

/// "2026-11" or "2026-11-15" to the first of that month.
pub fn parse_month(text: &str) -> Option<NaiveDate> {
    let t = text.trim();
    let t = if t.len() == 7 { format!("{t}-01") } else { t.to_string() };
    NaiveDate::parse_from_str(&t, "%Y-%m-%d").ok()
}

/// "2.5" means 2.5 percent, sent as 0.025. Blank means no rate.
#[allow(clippy::result_unit_err)]
pub fn parse_rate(text: &str) -> Result<Option<f64>, ()> {
    let t = text.trim().trim_end_matches('%').trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<f64>().map(|p| Some(p / 100.0)).map_err(|_| ())
}

fn parse_amount(text: &str) -> Option<i64> {
    let t: String = text.chars().filter(|c| *c != ',' && !c.is_whitespace()).collect();
    if t.is_empty() {
        Some(0)
    } else {
        t.parse().ok()
    }
}

impl Form {
    fn from_record(r: &SadaqahRecord) -> Form {
        Form {
            id: Some(r.id),
            version: r.row_version,
            month: r.month.format("%Y-%m").to_string(),
            salary: r.salary.to_string(),
            rate_percent: r.sadaqah_rate.map(|v| format!("{}", (v * 10_000.0).round() / 100.0)).unwrap_or_default(),
            planned: r.planned_sadaqah.to_string(),
            payment_date: r.payment_date.map(|d| d.to_string()).unwrap_or_default(),
            notes: r.notes.clone().unwrap_or_default(),
            ..Form::default()
        }
    }

    /// Typed input for the API, or the first thing that cannot be read as a value. The server validates the rest.
    pub fn input(&self) -> Result<SadaqahInput, (&'static str, String)> {
        let month = parse_month(&self.month).ok_or(("month", "Enter a month like 2026-11.".to_string()))?;
        let salary = parse_amount(&self.salary).ok_or(("salary", "Enter the salary as a whole number.".to_string()))?;
        let rate = parse_rate(&self.rate_percent).map_err(|_| ("sadaqah_rate", "Enter the rate as a percent, like 2.5.".to_string()))?;
        let planned = parse_amount(&self.planned).ok_or(("planned_sadaqah", "Enter the planned amount as a whole number.".to_string()))?;
        let payment_date = if self.payment_date.trim().is_empty() {
            None
        } else {
            Some(NaiveDate::parse_from_str(self.payment_date.trim(), "%Y-%m-%d").map_err(|_| ("payment_date", "Enter a date like 2026-11-15.".to_string()))?)
        };
        Ok(SadaqahInput {
            month,
            salary,
            sadaqah_rate: rate,
            planned_sadaqah: planned,
            payment_date,
            notes: (!self.notes.trim().is_empty()).then(|| self.notes.trim().to_string()),
        })
    }

    fn local_error(&self, name: &str) -> Option<String> {
        self.input().err().filter(|(f, _)| *f == name).map(|(_, m)| m)
    }
}

impl State {
    pub fn new() -> Self {
        Self { panel: QueryPanel::new("sadaqah", 25, true), summary: None, form: None, menu: None, confirm: None }
    }

    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        let api = env.api.clone();
        Task::batch([
            self.panel.start(env.api).map(Msg::Uq),
            Task::perform(async move { metrics::fetch(api, "sadaqah", &[metric::SADAQAH_SUMMARY], None).await }, Msg::Summary),
        ])
    }

    fn reload(&mut self, env: &Env) -> Task<Msg> {
        self.load_summary_and_list(env)
    }

    fn load_summary_and_list(&mut self, env: &Env) -> Task<Msg> {
        let api = env.api.clone();
        Task::batch([
            self.panel.update(Uq::Reload, env.api).map(Msg::Uq),
            Task::perform(async move { metrics::fetch(api, "sadaqah", &[metric::SADAQAH_SUMMARY], None).await }, Msg::Summary),
        ])
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Uq(m) => self.panel.update(m, env.api).map(Msg::Uq),
            Msg::Summary(Ok(m)) => {
                self.summary = metrics::value(&m, metric::SADAQAH_SUMMARY);
                Task::none()
            }
            Msg::Summary(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
            Msg::New => {
                self.form = Some(Form { month: env.today.format("%Y-%m").to_string(), ..Form::default() });
                Task::none()
            }
            Msg::Menu(r) => {
                self.menu = Some(r);
                Task::none()
            }
            Msg::CloseMenu => {
                self.menu = None;
                Task::none()
            }
            Msg::Edit(id) => {
                self.menu = None;
                let api = env.api.clone();
                Task::perform(async move { api.get::<SadaqahRecord>(&format!("/sadaqah-records/{id}")).await }, Msg::Opened)
            }
            Msg::Opened(Ok(r)) => {
                self.form = Some(Form::from_record(&r));
                Task::none()
            }
            Msg::Opened(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
            Msg::CloseDrawer => {
                self.form = None;
                Task::none()
            }
            Msg::Input(which, text) => {
                if let Some(f) = &mut self.form {
                    match which {
                        Field::Month => f.month = text,
                        Field::Salary => f.salary = text,
                        Field::Rate => f.rate_percent = text,
                        Field::Planned => f.planned = text,
                        Field::Payment => f.payment_date = text,
                        Field::Notes => f.notes = text,
                    }
                }
                Task::none()
            }
            Msg::FillPlanned => {
                if let Some(f) = &mut self.form {
                    if let (Some(s), Ok(Some(r))) = (parse_amount(&f.salary), parse_rate(&f.rate_percent)) {
                        f.planned = ((s as f64) * r).round().to_string();
                    }
                }
                Task::none()
            }
            Msg::Save => {
                let Some(f) = &mut self.form else { return Task::none() };
                let input = match f.input() {
                    Ok(i) => i,
                    Err((field, message)) => {
                        f.failure = Some(Failure {
                            status: 422,
                            code: "validation_failed".into(),
                            message: message.clone(),
                            errors: vec![shared::errors::FieldError { field: field.into(), code: "invalid".into(), message }],
                            current_version: None,
                        });
                        return Task::none();
                    }
                };
                f.saving = true;
                f.failure = None;
                let (api, id, version) = (env.api.clone(), f.id, f.version);
                Task::perform(
                    async move {
                        match id {
                            Some(id) => api.patch::<_, SadaqahRecord>(&format!("/sadaqah-records/{id}"), &input, Opts::if_match(version)).await,
                            None => api.post::<_, SadaqahRecord>("/sadaqah-records", &input, Opts::idempotent()).await,
                        }
                    },
                    Msg::Saved,
                )
            }
            Msg::Saved(Ok(r)) => {
                self.form = None;
                done(format!("Saved {}.", r.month.format("%B %Y")), fx);
                self.reload(env)
            }
            Msg::Saved(Err(f)) => {
                if f.is_session_expired() {
                    fx.push(Effect::SessionExpired);
                }
                if let Some(form) = &mut self.form {
                    form.saving = false;
                    if f.is_stale() {
                        fx.push(Effect::Toast(Tone::Warning, "This month was changed somewhere else. Close this form, reopen it and save again.".into()));
                    }
                    form.failure = Some(f);
                }
                Task::none()
            }
            Msg::AskDelete(r) => {
                self.menu = None;
                let version = self
                    .panel
                    .response
                    .as_ref()
                    .and_then(|resp| resp.rows.iter().find(|x| x.get("id").and_then(Json::as_i64) == Some(r.id)))
                    .and_then(|x| x.get("row_version").and_then(Json::as_i64))
                    .unwrap_or(0);
                self.confirm = Some((r, version));
                Task::none()
            }
            Msg::CancelDelete => {
                self.confirm = None;
                Task::none()
            }
            Msg::ConfirmDelete => {
                let Some((r, version)) = self.confirm.take() else { return Task::none() };
                let api = env.api.clone();
                Task::perform(async move { api.delete(&format!("/sadaqah-records/{}", r.id), Opts::if_match(version)).await }, Msg::Deleted)
            }
            Msg::Deleted(Ok(())) => {
                done("The month was deleted.", fx);
                self.reload(env)
            }
            Msg::Deleted(Err(f)) => {
                if f.is_stale() {
                    fx.push(Effect::Toast(Tone::Warning, "That month was changed somewhere else. The list has been reloaded.".into()));
                    return self.reload(env);
                }
                fail(&f, fx);
                Task::none()
            }
            Msg::Export => {
                let (api, req) = (env.api.clone(), self.panel.request());
                Task::perform(export::request(api, "sadaqah", req), Msg::Exported)
            }
            Msg::Exported(Ok(export::Outcome::Downloaded(name))) => {
                done(format!("Downloaded {name}."), fx);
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

    pub fn view<'a>(&'a self, ctx: &Ctx, env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let sym = env.settings.currency_symbol.clone();
        let mut kpis = iced::widget::Row::new().spacing(Space::M.px(scale));
        if let Some(s) = &self.summary {
            let cell = |e: Element<'a, Msg>| iced::widget::container(e).width(Length::FillPortion(1));
            kpis = kpis.push(cell(kpi_card(ctx, &s.months.to_string(), "Months planned", Some(IconName::Calendar))));
            kpis = kpis.push(cell(kpi_card(ctx, &s.paid_months.to_string(), "Months paid", Some(IconName::Check))));
            kpis = kpis.push(cell(kpi_card(ctx, &format_money(&sym, s.planned_so_far), "Planned so far", Some(IconName::Sadaqah))));
            kpis = kpis.push(cell(kpi_card(ctx, &format_money(&sym, s.annual_sadaqah), "Estimated yearly sadaqah", Some(IconName::Info))));
        }
        let controls = universal_query::controls(ctx, &self.panel, "sadaqah-search", vec![], Some(Msg::Export), Msg::Uq);
        let sym2 = sym.clone();
        let cell = move |ctx: &Ctx, f: &shared::query::FieldSchema, r: &Map<String, Json>| -> Option<Element<'a, Msg>> {
            match f.id.as_str() {
                "salary" | "planned_sadaqah" => r.get(&f.id).and_then(Json::as_i64).map(|n| styled(format_money(&sym2, n), TextStyle::Body, ctx.scale).into()),
                "sadaqah_rate" => Some(match r.get("sadaqah_rate").and_then(Json::as_f64) {
                    Some(v) => styled(format!("{:.2}%", v * 100.0), TextStyle::Body, ctx.scale).into(),
                    None => styled("—", TextStyle::Body, ctx.scale).color(color::TEXT_MUTED).into(),
                }),
                "paid" => Some(if r.get("paid").and_then(Json::as_bool).unwrap_or(false) {
                    badge(ctx, "Paid", Tone::Success)
                } else {
                    badge(ctx, "Not paid", Tone::Warning)
                }),
                "month" => r
                    .get("month")
                    .and_then(Json::as_str)
                    .and_then(|s| s.parse::<NaiveDate>().ok())
                    .map(|d| styled(d.format("%B %Y").to_string(), TextStyle::Body, ctx.scale).into()),
                _ => None,
            }
        };
        let action = |r: &Map<String, Json>| {
            Msg::Menu(RowRef { id: r.get("id").and_then(Json::as_i64).unwrap_or(0), month: r.get("month").and_then(Json::as_str).unwrap_or("").to_string() })
        };
        let g = grid::grid(
            ctx,
            &self.panel,
            &["month", "salary", "sadaqah_rate", "planned_sadaqah", "paid", "payment_date", "notes"],
            Msg::Uq,
            &cell,
            Some(&action),
        );
        column![
            section_header(
                ctx,
                "Sadaqah plan",
                Some("Salary, rate and planned giving, month by month."),
                Some(Button::primary("Add a month").icon(IconName::Plus).on_press(Msg::New).view(ctx))
            ),
            kpis,
            card(ctx, controls),
            card(ctx, g),
        ]
        .spacing(Space::L.px(scale))
        .into()
    }

    pub fn overlay<'a>(&'a self, ctx: &Ctx) -> Option<Overlay<'a, Msg>> {
        let ctx = *ctx;
        let scale = ctx.scale;
        if let Some(f) = &self.form {
            return Some(Overlay::new(Placement::Right, Msg::CloseDrawer, move || {
                let err = |name: &str| f.failure.as_ref().and_then(|x| x.field(name)).or_else(|| f.local_error(name).filter(|_| f.failure.is_some()));
                let mut body = column![
                    field("Month", TextField::new("sad-month", "2026-11", &f.month).on_input(|t| Msg::Input(Field::Month, t)).view(&ctx))
                        .required()
                        .error(err("month"))
                        .view(&ctx),
                    field("Salary", TextField::new("sad-salary", "0", &f.salary).on_input(|t| Msg::Input(Field::Salary, t)).view(&ctx))
                        .required()
                        .error(err("salary"))
                        .view(&ctx),
                    field("Sadaqah rate (%)", TextField::new("sad-rate", "2.5", &f.rate_percent).on_input(|t| Msg::Input(Field::Rate, t)).view(&ctx))
                        .error(err("sadaqah_rate"))
                        .view(&ctx),
                    field("Planned sadaqah", TextField::new("sad-planned", "0", &f.planned).on_input(|t| Msg::Input(Field::Planned, t)).view(&ctx))
                        .required()
                        .error(err("planned_sadaqah"))
                        .help("Leave the rate empty if you set the amount yourself.")
                        .view(&ctx),
                    Button::secondary("Fill from salary and rate").on_press(Msg::FillPlanned).view(&ctx),
                    field("Payment date", TextField::new("sad-paid", "2026-11-15", &f.payment_date).on_input(|t| Msg::Input(Field::Payment, t)).view(&ctx))
                        .help("Leave empty while the month is not paid.")
                        .error(err("payment_date"))
                        .view(&ctx),
                    field("Notes", TextField::new("sad-notes", "Optional", &f.notes).on_input(|t| Msg::Input(Field::Notes, t)).view(&ctx))
                        .error(err("notes"))
                        .view(&ctx),
                ]
                .spacing(Space::M.px(scale));
                if let Some(fail) = &f.failure {
                    if fail.errors.is_empty() {
                        body = body.push(alert(&ctx, Tone::Error, fail.message.clone()));
                    }
                }
                let footer = row![
                    Button::secondary("Cancel").on_press(Msg::CloseDrawer).view(&ctx),
                    Button::primary("Save").icon(IconName::Save).loading(f.saving).on_press(Msg::Save).view(&ctx)
                ]
                .spacing(Space::S.px(scale))
                .align_y(Alignment::Center);
                drawer(&ctx, if f.id.is_some() { "Edit month" } else { "Add a month" }, Msg::CloseDrawer, body, Some(footer.into()))
            }));
        }
        if let Some(r) = self.menu.clone() {
            return Some(Overlay::new(Placement::Center, Msg::CloseMenu, move || {
                menu(
                    &ctx,
                    vec![
                        MenuItem::new("Edit", IconName::Edit, Msg::Edit(r.id)),
                        MenuItem::new("Delete", IconName::Trash, Msg::AskDelete(r.clone())).danger(),
                        MenuItem::new("Close", IconName::Close, Msg::CloseMenu),
                    ],
                )
            }));
        }
        let (r, _) = self.confirm.clone()?;
        Some(Overlay::new(Placement::Center, Msg::CancelDelete, move || {
            dialog(
                &ctx,
                "Delete this month?",
                styled(format!("The sadaqah record for {} will be removed. This cannot be undone.", r.month), TextStyle::Body, ctx.scale).color(color::TEXT),
                vec![Button::secondary("Keep it").on_press(Msg::CancelDelete).view(&ctx), Button::danger("Delete").on_press(Msg::ConfirmDelete).view(&ctx)],
            )
        }))
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_rates_are_read_the_way_people_type_them() {
        assert_eq!(parse_month("2026-11"), NaiveDate::from_ymd_opt(2026, 11, 1));
        assert_eq!(parse_month(" 2026-11-15 "), NaiveDate::from_ymd_opt(2026, 11, 15));
        assert_eq!(parse_month("November"), None);
        assert_eq!(parse_rate("2.5"), Ok(Some(0.025)));
        assert_eq!(parse_rate(" 2.5 % "), Ok(Some(0.025)));
        assert_eq!(parse_rate(""), Ok(None));
        assert_eq!(parse_rate("abc"), Err(()));
        assert_eq!(parse_amount("1,200"), Some(1200));
        assert_eq!(parse_amount(""), Some(0));
        assert_eq!(parse_amount("12x"), None);
    }

    #[test]
    fn the_form_names_the_field_it_cannot_read() {
        let mut f = Form { month: "2026-11".into(), salary: "100000".into(), rate_percent: "2".into(), planned: "2000".into(), ..Form::default() };
        let i = f.input().unwrap();
        assert_eq!((i.salary, i.sadaqah_rate, i.planned_sadaqah, i.payment_date), (100_000, Some(0.02), 2_000, None));
        f.salary = "lots".into();
        assert_eq!(f.input().unwrap_err().0, "salary");
        f.salary = "1".into();
        f.payment_date = "yesterday".into();
        assert_eq!(f.input().unwrap_err().0, "payment_date");
    }

    #[test]
    fn a_stored_month_fills_the_form_with_a_percent_rate() {
        let r = SadaqahRecord {
            id: 3,
            month: NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(),
            salary: 100_000,
            sadaqah_rate: Some(0.025),
            planned_sadaqah: 2_500,
            payment_date: None,
            notes: Some("n".into()),
            row_version: 4,
        };
        let f = Form::from_record(&r);
        assert_eq!((f.id, f.version, f.month.as_str(), f.rate_percent.as_str(), f.planned.as_str()), (Some(3), 4, "2026-11", "2.5", "2500"));
        assert_eq!(f.input().unwrap().sadaqah_rate, Some(0.025));
    }
}
