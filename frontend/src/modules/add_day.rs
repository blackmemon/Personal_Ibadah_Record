//! Add or edit one day of salah. Picking a date loads the stored record (if any); saving creates it or
//! updates it with the version that was loaded (`If-Match`), so a change made elsewhere is noticed.

use chrono::NaiveDate;
use iced::widget::{column, row};
use iced::{Alignment, Task};
use serde_json::Value as Json;
use shared::modules::prayers::{Prayer, PrayerInput, PrayerRecord};
use shared::query::{FilterNode, Operator, PageRequest, QueryRequest, QueryResponse, Value};

use super::{done, fail, Effect, Env};
use crate::components::alert::alert;
use crate::components::badge::Tone;
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::checkbox::checkbox;
use crate::components::date_picker::{calendar, DatePicker, Event as CalEvent};
use crate::components::dialog::dialog;
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::section_header::section_header;
use crate::components::spinner::spinner;
use crate::components::{Ctx, Element};
use crate::layouts::overlay_host::{Overlay, Placement};
use crate::navigation::Route;
use crate::services::api::{ApiResult, Failure, Opts};
use crate::services::browser;
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, TextStyle};

#[derive(Debug, Clone)]
pub enum Msg {
    Calendar(CalEvent),
    Toggle(Prayer, bool),
    All(bool),
    Notes(String),
    Loaded(NaiveDate, ApiResult<QueryResponse>),
    Save,
    Saved(ApiResult<PrayerRecord>),
    AskDelete,
    CancelDelete,
    ConfirmDelete,
    Deleted(ApiResult<()>),
    Back,
}

pub struct State {
    pub date: NaiveDate,
    pub picker: DatePicker,
    pub flags: [bool; 5],
    pub notes: String,
    pub existing: Option<PrayerRecord>,
    pub loading: bool,
    pub saving: bool,
    pub failure: Option<Failure>,
    pub confirm_delete: bool,
}

pub fn record_of(row: &serde_json::Map<String, Json>) -> Option<PrayerRecord> {
    serde_json::from_value(Json::Object(row.clone())).ok()
}

impl State {
    pub fn new(today: NaiveDate) -> Self {
        Self {
            date: today,
            picker: DatePicker::showing(today),
            flags: [false; 5],
            notes: String::new(),
            existing: None,
            loading: false,
            saving: false,
            failure: None,
            confirm_delete: false,
        }
    }

    /// Open the form on a date and load what is stored for it.
    pub fn open(&mut self, date: NaiveDate, env: &Env) -> Task<Msg> {
        self.date = date;
        self.picker = DatePicker::showing(date);
        self.flags = [false; 5];
        self.notes.clear();
        self.existing = None;
        self.failure = None;
        self.confirm_delete = false;
        self.loading = true;
        let api = env.api.clone();
        let req = QueryRequest {
            filter: Some(FilterNode::rule("date", Operator::Equals, Value::Text(date.to_string()))),
            page: PageRequest::Offset { page: 1, size: 1 },
            ..QueryRequest::default()
        };
        Task::perform(async move { api.post::<_, QueryResponse>("/query/prayers", &req, Opts::default()).await }, move |r| Msg::Loaded(date, r))
    }

    fn input(&self) -> PrayerInput {
        PrayerInput {
            date: self.date,
            fajr: self.flags[0],
            dhuhr: self.flags[1],
            asr: self.flags[2],
            maghrib: self.flags[3],
            isha: self.flags[4],
            notes: (!self.notes.trim().is_empty()).then(|| self.notes.trim().to_string()),
        }
    }

    fn apply(&mut self, r: Option<PrayerRecord>) {
        match &r {
            Some(r) => {
                self.flags = Prayer::ALL.map(|p| r.done(p));
                self.notes = r.notes.clone().unwrap_or_default();
            }
            None => {
                self.flags = [false; 5];
                self.notes.clear();
            }
        }
        self.existing = r;
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Calendar(e) => match self.picker.update(e, env.today) {
                Some(d) => self.open(d, env),
                None => Task::none(),
            },
            Msg::Toggle(p, v) => {
                self.flags[p.index()] = v;
                Task::none()
            }
            Msg::All(v) => {
                self.flags = [v; 5];
                Task::none()
            }
            Msg::Notes(t) => {
                self.notes = t;
                Task::none()
            }
            Msg::Loaded(date, result) => {
                if date != self.date {
                    return Task::none();
                }
                self.loading = false;
                match result {
                    Ok(r) => self.apply(r.rows.first().and_then(record_of)),
                    Err(f) => {
                        fail(&f, fx);
                        self.failure = Some(f);
                    }
                }
                Task::none()
            }
            Msg::Save => {
                self.saving = true;
                self.failure = None;
                let (api, input, existing) = (env.api.clone(), self.input(), self.existing.clone());
                Task::perform(
                    async move {
                        match existing {
                            Some(r) => api.patch::<_, PrayerRecord>(&format!("/prayer-records/{}", r.id), &input, Opts::if_match(r.row_version)).await,
                            None => api.post::<_, PrayerRecord>("/prayer-records", &input, Opts::idempotent()).await,
                        }
                    },
                    Msg::Saved,
                )
            }
            Msg::Saved(Ok(r)) => {
                self.saving = false;
                done(format!("Saved {}.", browser::short_date(r.date)), fx);
                self.existing = Some(r);
                fx.push(Effect::Navigate(Route::Daily));
                Task::none()
            }
            Msg::Saved(Err(f)) => {
                self.saving = false;
                if f.is_stale() {
                    fx.push(Effect::Toast(Tone::Warning, "This day was changed somewhere else. It has been reloaded; check it and save again.".into()));
                    self.failure = None;
                    return self.open(self.date, env);
                }
                if f.is_session_expired() {
                    fx.push(Effect::SessionExpired);
                }
                self.failure = Some(f);
                Task::none()
            }
            Msg::AskDelete => {
                self.confirm_delete = self.existing.is_some();
                Task::none()
            }
            Msg::CancelDelete => {
                self.confirm_delete = false;
                Task::none()
            }
            Msg::ConfirmDelete => {
                self.confirm_delete = false;
                let Some(r) = self.existing.clone() else { return Task::none() };
                let api = env.api.clone();
                Task::perform(async move { api.delete(&format!("/prayer-records/{}", r.id), Opts::if_match(r.row_version)).await }, Msg::Deleted)
            }
            Msg::Deleted(Ok(())) => {
                done("The day was deleted.", fx);
                self.existing = None;
                fx.push(Effect::Navigate(Route::Daily));
                Task::none()
            }
            Msg::Deleted(Err(f)) => {
                if f.is_stale() {
                    fx.push(Effect::Toast(Tone::Warning, "This day was changed somewhere else. It has been reloaded.".into()));
                    return self.open(self.date, env);
                }
                fail(&f, fx);
                Task::none()
            }
            Msg::Back => {
                fx.push(Effect::Navigate(Route::Daily));
                Task::none()
            }
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx, env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let week = env.settings.week_starts_on;
        let cal = calendar(ctx, &self.picker, week, Some(self.date), &|_| None, Msg::Calendar);
        let all_on = self.flags.iter().all(|f| *f);
        let mut boxes = column![].spacing(Space::S.px(scale));
        for p in Prayer::ALL {
            boxes = boxes.push(checkbox(ctx, p.name(), self.flags[p.index()], move |v| Msg::Toggle(p, v)));
        }
        let shortcuts = row![
            Button::secondary("Mark all").on_press_if(!all_on, Msg::All(true)).view(ctx),
            Button::secondary("Clear all").on_press_if(self.flags.iter().any(|f| *f), Msg::All(false)).view(ctx),
        ]
        .spacing(Space::S.px(scale));
        let title = if self.existing.is_some() { "Edit this day" } else { "Add this day" };
        let mut form = column![
            styled(browser::long_date(self.date), TextStyle::H2, scale).color(color::TEXT),
            field("Prayers", column![boxes, shortcuts].spacing(Space::M.px(scale)))
                .help("Tick every prayer you completed.")
                .error(self.failure.as_ref().and_then(|f| f.field("date")))
                .view(ctx),
            field("Notes", TextField::new("day-notes", "Optional note", &self.notes).on_input(Msg::Notes).view(ctx))
                .error(self.failure.as_ref().and_then(|f| f.field("notes")))
                .view(ctx),
        ]
        .spacing(Space::L.px(scale));
        if self.loading {
            form = form.push(spinner(ctx, "Loading this day…"));
        }
        if let Some(f) = &self.failure {
            if f.errors.is_empty() {
                form = form.push(alert(ctx, Tone::Error, f.message.clone()));
            }
        }
        let mut actions = row![
            Button::secondary("Back to records").icon(IconName::ChevronLeft).on_press(Msg::Back).view(ctx),
            Button::primary("Save").icon(IconName::Save).loading(self.saving).on_press_if(!self.loading, Msg::Save).view(ctx),
        ]
        .spacing(Space::S.px(scale))
        .align_y(Alignment::Center);
        if self.existing.is_some() {
            actions = actions.push(Button::danger("Delete day").icon(IconName::Trash).on_press(Msg::AskDelete).view(ctx));
        }
        column![
            section_header(ctx, title, Some("Pick a date, tick the prayers, save."), None),
            card(ctx, cal),
            card(ctx, column![form, actions.wrap()].spacing(Space::L.px(scale))),
        ]
        .spacing(Space::L.px(scale))
        .into()
    }

    pub fn overlay<'a>(&'a self, ctx: &Ctx) -> Option<Overlay<'a, Msg>> {
        if !self.confirm_delete {
            return None;
        }
        let ctx = *ctx;
        Some(Overlay::new(Placement::Center, Msg::CancelDelete, move || {
            dialog(
                &ctx,
                "Delete this day?",
                styled(format!("The record for {} will be removed. This cannot be undone.", browser::short_date(self.date)), TextStyle::Body, ctx.scale)
                    .color(color::TEXT),
                vec![Button::secondary("Keep it").on_press(Msg::CancelDelete).view(&ctx), Button::danger("Delete").on_press(Msg::ConfirmDelete).view(&ctx)],
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::modules::settings::Settings;
    use shared::session::SessionInfo;

    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, day).unwrap()
    }

    #[test]
    fn rows_become_records_and_fill_the_form() {
        let row = serde_json::json!({"id": 4, "date": "2026-11-02", "fajr": true, "dhuhr": false, "asr": true, "maghrib": false, "isha": false, "completed": 2, "notes": "ok", "row_version": 3});
        let r = record_of(row.as_object().unwrap()).unwrap();
        assert_eq!((r.id, r.row_version, r.count()), (4, 3, 2));
        let mut s = State::new(d(2));
        s.apply(Some(r));
        assert_eq!((s.flags, s.notes.as_str()), ([true, false, true, false, false], "ok"));
        s.apply(None);
        assert_eq!((s.flags, s.existing.is_none()), ([false; 5], true));
    }

    #[test]
    fn input_trims_notes_and_keeps_the_date() {
        let mut s = State::new(d(2));
        s.flags = [true; 5];
        s.notes = "   ".into();
        assert_eq!(s.input().notes, None);
        s.notes = "  hello ".into();
        let i = s.input();
        assert_eq!((i.notes.as_deref(), i.date, i.isha), (Some("hello"), d(2), true));
    }

    #[test]
    fn deleting_needs_an_existing_record_and_a_confirmation() {
        let api = crate::services::api::Api::new("http://x".into());
        let settings = Settings::default();
        let session: SessionInfo = serde_json::from_value(serde_json::json!({"user": {"id":1,"username":"a","role":"admin","active":true,"mfa_enabled":false,"created_at":"t","last_login_at":null,"row_version":1},"csrf_token":"c","permissions":[],"idle_timeout_secs":1200,"idle_expires_at":"t","hard_expires_at":"t"})).unwrap();
        let env = Env { api: &api, session: &session, settings: &settings, today: d(28) };
        let mut s = State::new(d(2));
        let mut fx = vec![];
        let _ = s.update(Msg::AskDelete, &env, &mut fx);
        assert!(!s.confirm_delete, "nothing to delete yet");
        s.existing = Some(PrayerRecord::new(d(2)));
        let _ = s.update(Msg::AskDelete, &env, &mut fx);
        assert!(s.confirm_delete);
        let _ = s.update(Msg::CancelDelete, &env, &mut fx);
        assert!(!s.confirm_delete);
    }
}
