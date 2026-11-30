//! General settings in a form card, and the text size of this browser.

use iced::widget::column;
use iced::Task;
use shared::modules::calendar::WeekStart;
use shared::modules::settings::Settings;

use super::{done, fail, Effect, Env};
use crate::components::alert::alert;
use crate::components::badge::Tone;
use crate::components::form::{cancel_save, form_card};
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::section_header::section_header;
use crate::components::select::select;
use crate::components::switch::switch;
use crate::components::{Ctx, Element};
use crate::navigation::Route;
use crate::services::api::{ApiResult, Failure, Opts};
use crate::theme::space::Space;

#[derive(Debug, Clone, PartialEq)]
pub struct YearOption(pub Option<i32>);

impl std::fmt::Display for YearOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(y) => write!(f, "{y}"),
            None => write!(f, "All years"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeekOption(pub WeekStart);

impl std::fmt::Display for WeekOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", if self.0 == WeekStart::Monday { "Monday" } else { "Sunday" })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleOption(pub u32);

impl std::fmt::Display for ScaleOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}%", self.0)
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Year(YearOption),
    Week(WeekOption),
    Future(bool),
    Currency(String),
    Scale(ScaleOption),
    Save,
    Saved(ApiResult<Settings>),
    Cancel,
}

pub struct State {
    pub draft: Settings,
    pub saving: bool,
    pub failure: Option<Failure>,
    pub scale_percent: u32,
}

impl State {
    pub fn new(current: &Settings, scale: f32) -> Self {
        Self { draft: current.clone(), saving: false, failure: None, scale_percent: (scale * 100.0).round() as u32 }
    }

    pub fn reset(&mut self, current: &Settings) {
        self.draft = current.clone();
        self.failure = None;
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Year(y) => self.draft.default_view_year = y.0,
            Msg::Week(w) => self.draft.week_starts_on = w.0,
            Msg::Future(v) => self.draft.future_planning_enabled = v,
            Msg::Currency(t) => self.draft.currency_symbol = t,
            Msg::Scale(s) => {
                self.scale_percent = s.0;
                fx.push(Effect::TextScale(s.0 as f32 / 100.0));
            }
            Msg::Cancel => {
                self.reset(env.settings);
                fx.push(Effect::Navigate(Route::Dashboard));
            }
            Msg::Save => {
                self.saving = true;
                self.failure = None;
                let (api, s) = (env.api.clone(), self.draft.clone());
                return Task::perform(async move { api.patch::<_, Settings>("/settings", &s, Opts::default()).await }, Msg::Saved);
            }
            Msg::Saved(Ok(s)) => {
                self.saving = false;
                self.draft = s.clone();
                done("Settings saved.", fx);
                fx.push(Effect::SettingsChanged(s));
            }
            Msg::Saved(Err(f)) => {
                self.saving = false;
                fail(&f, fx);
                self.failure = Some(f);
            }
        }
        Task::none()
    }

    pub fn view<'a>(&'a self, ctx: &Ctx, env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let this_year = chrono::Datelike::year(&env.today);
        let mut years = vec![YearOption(None)];
        years.extend((this_year - 6..=this_year + 1).rev().map(|y| YearOption(Some(y))));
        let err = |n: &str| self.failure.as_ref().and_then(|f| f.field(n));
        let fields = vec![
            field("Year shown first on the dashboard", select(ctx, years, Some(YearOption(self.draft.default_view_year)), Msg::Year))
                .error(err("default_view_year"))
                .view(ctx),
            field(
                "Week starts on",
                select(ctx, vec![WeekOption(WeekStart::Sunday), WeekOption(WeekStart::Monday)], Some(WeekOption(self.draft.week_starts_on)), Msg::Week),
            )
            .view(ctx),
            field("Currency symbol", TextField::new("currency", "Rs", &self.draft.currency_symbol).on_input(Msg::Currency).view(ctx))
                .error(err("currency_symbol"))
                .help("Shown next to sadaqah amounts.")
                .view(ctx),
            switch(
                ctx,
                "Allow future planning",
                Some("Lets you record days after today and counts them in the numbers."),
                self.draft.future_planning_enabled,
                Msg::Future,
            ),
            field("Text size (this browser)", select(ctx, [100, 125, 150, 200].map(ScaleOption).to_vec(), Some(ScaleOption(self.scale_percent)), Msg::Scale))
                .help("Makes everything larger. Your browser zoom works too.")
                .view(ctx),
        ];
        let mut col = column![section_header(ctx, "Settings", Some("These apply to your own account."), None)].spacing(Space::L.px(scale));
        if let Some(f) = &self.failure {
            if f.errors.is_empty() {
                col = col.push(alert(ctx, Tone::Error, f.message.clone()));
            }
        }
        col.push(form_card(ctx, "General", fields, cancel_save(ctx, Msg::Cancel, (!self.saving).then_some(Msg::Save), self.saving))).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::session::SessionInfo;

    fn env_parts() -> (crate::services::api::Api, Settings, SessionInfo) {
        let s: SessionInfo = serde_json::from_value(serde_json::json!({"user": {"id":1,"username":"a","role":"member","active":true,"mfa_enabled":false,"created_at":"t","last_login_at":null,"row_version":1},"csrf_token":"c","permissions":[],"idle_timeout_secs":1200,"idle_expires_at":"t","hard_expires_at":"t"})).unwrap();
        (crate::services::api::Api::new("http://x".into()), Settings::default(), s)
    }

    #[test]
    fn choices_edit_the_draft_and_text_size_is_an_effect() {
        let (api, settings, session) = env_parts();
        let env = Env { api: &api, session: &session, settings: &settings, today: chrono::NaiveDate::from_ymd_opt(2026, 11, 28).unwrap() };
        let mut s = State::new(&settings, 1.0);
        let mut fx = vec![];
        let _ = s.update(Msg::Year(YearOption(Some(2026))), &env, &mut fx);
        let _ = s.update(Msg::Week(WeekOption(WeekStart::Monday)), &env, &mut fx);
        let _ = s.update(Msg::Future(true), &env, &mut fx);
        let _ = s.update(Msg::Scale(ScaleOption(150)), &env, &mut fx);
        assert_eq!((s.draft.default_view_year, s.draft.week_starts_on, s.draft.future_planning_enabled), (Some(2026), WeekStart::Monday, true));
        assert_eq!(fx, vec![Effect::TextScale(1.5)]);
        let mut fx = vec![];
        let _ = s.update(Msg::Cancel, &env, &mut fx);
        assert_eq!((s.draft, fx), (Settings::default(), vec![Effect::Navigate(Route::Dashboard)]));
    }
}
