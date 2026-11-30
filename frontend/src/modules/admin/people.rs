//! People: the list on the shared query UI, a drawer to add or change a person, and erasing a person.

use iced::widget::{column, row};
use iced::{Alignment, Length, Task};
use serde_json::{Map, Value as Json};
use shared::modules::users::{NewUser, Role, UserPatch, UserView};

use crate::components::alert::alert;
use crate::components::avatar::avatar;
use crate::components::badge::{badge, Tone};
use crate::components::button::Button;
use crate::components::card::card;
use crate::components::dialog::dialog;
use crate::components::drawer::drawer;
use crate::components::input::TextField;
use crate::components::label::field;
use crate::components::menu::{menu, MenuItem};
use crate::components::section_header::section_header;
use crate::components::select::select;
use crate::components::switch::switch;
use crate::components::{Ctx, Element};
use crate::layouts::overlay_host::{Overlay, Placement};
use crate::modules::{done, fail, Effect, Env};
use crate::services::api::{ApiResult, Failure, Opts};
use crate::theme::color;
use crate::theme::space::Space;
use crate::theme::{styled, IconName, Size, TextStyle};
use crate::universal_query::{self, grid, Msg as Uq, QueryPanel};
use shared::modules::users::Confirm;

#[derive(Debug, Clone, PartialEq)]
pub struct RoleChoice(pub Role);

impl std::fmt::Display for RoleChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.label())
    }
}

#[derive(Debug, Clone)]
pub struct Person {
    pub id: i64,
    pub version: i64,
    pub username: String,
}

#[derive(Debug, Clone, Default)]
pub struct Form {
    pub editing: Option<Person>,
    pub username: String,
    pub password: String,
    pub role: Option<Role>,
    pub active: bool,
    pub saving: bool,
    pub failure: Option<Failure>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Uq(Uq),
    New,
    Menu(Person, Role, bool),
    CloseMenu,
    Edit,
    CloseDrawer,
    Username(String),
    Password(String),
    RoleChosen(RoleChoice),
    Active(bool),
    Save,
    Saved(ApiResult<UserView>),
    AskErase,
    CancelErase,
    ConfirmErase,
    Erased(ApiResult<()>),
}

pub struct State {
    pub panel: QueryPanel,
    pub form: Option<Form>,
    pub menu: Option<(Person, Role, bool)>,
    pub erase: Option<Person>,
}

impl Default for State {
    fn default() -> Self {
        Self { panel: QueryPanel::new("users", 25, false), form: None, menu: None, erase: None }
    }
}

impl State {
    pub fn load(&mut self, env: &Env) -> Task<Msg> {
        self.panel.start(env.api).map(Msg::Uq)
    }

    fn reload(&mut self, env: &Env) -> Task<Msg> {
        self.panel.update(Uq::Reload, env.api).map(Msg::Uq)
    }

    pub fn update(&mut self, msg: Msg, env: &Env, fx: &mut Vec<Effect>) -> Task<Msg> {
        match msg {
            Msg::Uq(m) => {
                if let Uq::Loaded(_, Err(f)) = &m {
                    fail(f, fx);
                }
                self.panel.update(m, env.api).map(Msg::Uq)
            }
            Msg::New => {
                self.form = Some(Form { role: Some(Role::Member), active: true, ..Form::default() });
                Task::none()
            }
            Msg::Menu(p, r, a) => {
                self.menu = Some((p, r, a));
                Task::none()
            }
            Msg::CloseMenu => {
                self.menu = None;
                Task::none()
            }
            Msg::Edit => {
                if let Some((p, r, a)) = self.menu.take() {
                    self.form = Some(Form { editing: Some(p), role: Some(r), active: a, ..Form::default() });
                }
                Task::none()
            }
            Msg::CloseDrawer => {
                self.form = None;
                Task::none()
            }
            Msg::Username(t) => {
                if let Some(f) = &mut self.form {
                    f.username = t;
                }
                Task::none()
            }
            Msg::Password(t) => {
                if let Some(f) = &mut self.form {
                    f.password = t;
                }
                Task::none()
            }
            Msg::RoleChosen(r) => {
                if let Some(f) = &mut self.form {
                    f.role = Some(r.0);
                }
                Task::none()
            }
            Msg::Active(a) => {
                if let Some(f) = &mut self.form {
                    f.active = a;
                }
                Task::none()
            }
            Msg::Save => {
                let Some(f) = &mut self.form else { return Task::none() };
                f.saving = true;
                f.failure = None;
                let api = env.api.clone();
                match f.editing.clone() {
                    None => {
                        let body = NewUser { username: f.username.clone(), password: f.password.clone(), role: f.role.unwrap_or(Role::Member) };
                        Task::perform(async move { api.post::<_, UserView>("/users", &body, Opts::idempotent()).await }, Msg::Saved)
                    }
                    Some(p) => {
                        let patch = UserPatch { role: f.role, active: Some(f.active), password: (!f.password.is_empty()).then(|| f.password.clone()) };
                        Task::perform(async move { api.patch::<_, UserView>(&format!("/users/{}", p.id), &patch, Opts::if_match(p.version)).await }, Msg::Saved)
                    }
                }
            }
            Msg::Saved(Ok(u)) => {
                self.form = None;
                done(format!("Saved {}.", u.username), fx);
                self.reload(env)
            }
            Msg::Saved(Err(f)) => {
                if f.is_session_expired() {
                    fx.push(Effect::SessionExpired);
                }
                if let Some(form) = &mut self.form {
                    form.saving = false;
                    if f.is_stale() {
                        fx.push(Effect::Toast(Tone::Warning, "This person was changed somewhere else. Close the form, reopen it and try again.".into()));
                    }
                    form.failure = Some(f);
                }
                Task::none()
            }
            Msg::AskErase => {
                self.erase = self.menu.take().map(|(p, _, _)| p);
                Task::none()
            }
            Msg::CancelErase => {
                self.erase = None;
                Task::none()
            }
            Msg::ConfirmErase => {
                let Some(p) = self.erase.take() else { return Task::none() };
                let api = env.api.clone();
                Task::perform(async move { api.post_unit(&format!("/users/{}/erase", p.id), &Confirm { confirm: true }).await }, Msg::Erased)
            }
            Msg::Erased(Ok(())) => {
                done("The person's records were deleted and the account closed.", fx);
                self.reload(env)
            }
            Msg::Erased(Err(f)) => {
                fail(&f, fx);
                Task::none()
            }
        }
    }

    pub fn view<'a>(&'a self, ctx: &Ctx, _env: &Env) -> Element<'a, Msg> {
        let scale = ctx.scale;
        let controls = universal_query::controls(ctx, &self.panel, "people-search", vec![], None, Msg::Uq);
        let cell = |ctx: &Ctx, f: &shared::query::FieldSchema, r: &Map<String, Json>| -> Option<Element<'a, Msg>> {
            match f.id.as_str() {
                "username" => {
                    let name = universal_query::text_of(r, "username");
                    let initials: String = name.chars().filter(|c| c.is_alphanumeric()).take(2).collect::<String>().to_uppercase();
                    Some(
                        row![avatar(ctx, &initials, Size::Avatar), styled(name, TextStyle::Body, ctx.scale).color(color::TEXT)]
                            .spacing(Space::S.px(ctx.scale))
                            .align_y(Alignment::Center)
                            .into(),
                    )
                }
                "role" => Some(badge(ctx, if r.get("role").and_then(Json::as_str) == Some("admin") { "Admin" } else { "Member" }, Tone::Info)),
                "active" => Some(if r.get("active").and_then(Json::as_bool).unwrap_or(false) {
                    badge(ctx, "Active", Tone::Success)
                } else {
                    badge(ctx, "Deactivated", Tone::Warning)
                }),
                "mfa_enabled" => Some(if r.get("mfa_enabled").and_then(Json::as_bool).unwrap_or(false) {
                    badge(ctx, "On", Tone::Success)
                } else {
                    badge(ctx, "Off", Tone::Neutral)
                }),
                _ => None,
            }
        };
        let action = |r: &Map<String, Json>| {
            Msg::Menu(
                Person {
                    id: r.get("id").and_then(Json::as_i64).unwrap_or(0),
                    version: r.get("row_version").and_then(Json::as_i64).unwrap_or(0),
                    username: universal_query::text_of(r, "username"),
                },
                if r.get("role").and_then(Json::as_str) == Some("admin") { Role::Admin } else { Role::Member },
                r.get("active").and_then(Json::as_bool).unwrap_or(false),
            )
        };
        let g = grid::grid(ctx, &self.panel, &["username", "role", "active", "mfa_enabled", "last_login_at", "created_at"], Msg::Uq, &cell, Some(&action));
        column![
            section_header(
                ctx,
                "People",
                Some("Add people and manage their access."),
                Some(Button::primary("Add a person").icon(IconName::Plus).on_press(Msg::New).view(ctx))
            ),
            card(ctx, controls),
            card(ctx, g)
        ]
        .spacing(Space::L.px(scale))
        .into()
    }

    pub fn overlay<'a>(&'a self, ctx: &Ctx) -> Option<Overlay<'a, Msg>> {
        let ctx = *ctx;
        let scale = ctx.scale;
        if let Some(f) = &self.form {
            return Some(Overlay::new(Placement::Right, Msg::CloseDrawer, move || {
                let err = |n: &str| f.failure.as_ref().and_then(|x| x.field(n));
                let mut body = column![].spacing(Space::M.px(scale));
                match &f.editing {
                    None => {
                        body = body.push(
                            field("Username", TextField::new("person-name", "letters, numbers, . - _", &f.username).on_input(Msg::Username).view(&ctx))
                                .required()
                                .error(err("username"))
                                .view(&ctx),
                        )
                    }
                    Some(p) => body = body.push(styled(p.username.clone(), TextStyle::H3, scale).color(color::TEXT)),
                }
                body = body.push(
                    field("Role", select(&ctx, vec![RoleChoice(Role::Member), RoleChoice(Role::Admin)], f.role.map(RoleChoice), Msg::RoleChosen)).view(&ctx),
                );
                if f.editing.is_some() {
                    body = body.push(switch(&ctx, "Active", Some("A deactivated person cannot sign in."), f.active, Msg::Active));
                }
                body = body.push(
                    field(
                        if f.editing.is_some() { "New password (leave empty to keep)" } else { "Password" },
                        TextField::new("person-pw", "", &f.password).secure().on_input(Msg::Password).view(&ctx),
                    )
                    .help("At least 10 characters.")
                    .error(err("password"))
                    .view(&ctx),
                );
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
                drawer(&ctx, if f.editing.is_some() { "Change a person" } else { "Add a person" }, Msg::CloseDrawer, body, Some(footer.into()))
            }));
        }
        if let Some((p, _, _)) = self.menu.clone() {
            return Some(Overlay::new(Placement::Center, Msg::CloseMenu, move || {
                column![
                    iced::widget::container(styled(p.username.clone(), TextStyle::H3, ctx.scale).color(color::TEXT_ON_DARK))
                        .padding(crate::theme::space::pad(Space::S, ctx.scale)),
                    menu(
                        &ctx,
                        vec![
                            MenuItem::new("Change role or access", IconName::Edit, Msg::Edit),
                            MenuItem::new("Delete records and close account", IconName::Trash, Msg::AskErase).danger(),
                            MenuItem::new("Close", IconName::Close, Msg::CloseMenu)
                        ]
                    ),
                ]
                .width(Length::Shrink)
                .into()
            }));
        }
        let p = self.erase.clone()?;
        Some(Overlay::new(Placement::Center, Msg::CancelErase, move || {
            dialog(
                &ctx,
                "Delete this person's records?",
                styled(format!("All records of {} are deleted and the account is closed. This cannot be undone.", p.username), TextStyle::Body, ctx.scale)
                    .color(color::TEXT),
                vec![
                    Button::secondary("Cancel").on_press(Msg::CancelErase).view(&ctx),
                    Button::danger("Delete and close").on_press(Msg::ConfirmErase).view(&ctx),
                ],
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_choices_read_in_words() {
        assert_eq!(RoleChoice(Role::Admin).to_string(), "Admin");
        assert_eq!(RoleChoice(Role::Member).to_string(), "Member");
    }

    #[test]
    fn opening_the_menu_then_edit_prefills_the_form() {
        let api = crate::services::api::Api::new("http://x".into());
        let settings = shared::modules::settings::Settings::default();
        let session: shared::session::SessionInfo = serde_json::from_value(serde_json::json!({"user": {"id":1,"username":"a","role":"admin","active":true,"mfa_enabled":false,"created_at":"t","last_login_at":null,"row_version":1},"csrf_token":"c","permissions":[],"idle_timeout_secs":1200,"idle_expires_at":"t","hard_expires_at":"t"})).unwrap();
        let env = Env { api: &api, session: &session, settings: &settings, today: chrono::NaiveDate::from_ymd_opt(2026, 11, 28).unwrap() };
        let mut s = State::default();
        let mut fx = vec![];
        let p = Person { id: 4, version: 2, username: "sara".into() };
        let _ = s.update(Msg::Menu(p, Role::Member, true), &env, &mut fx);
        let _ = s.update(Msg::Edit, &env, &mut fx);
        let f = s.form.as_ref().unwrap();
        assert_eq!((f.editing.as_ref().map(|p| p.version), f.role, f.active), (Some(2), Some(Role::Member), true));
        assert!(s.menu.is_none());
        let _ = s.update(Msg::Menu(Person { id: 5, version: 1, username: "omar".into() }, Role::Member, true), &env, &mut fx);
        let _ = s.update(Msg::AskErase, &env, &mut fx);
        assert_eq!(s.erase.as_ref().map(|p| p.id), Some(5));
        let _ = s.update(Msg::CancelErase, &env, &mut fx);
        assert!(s.erase.is_none());
    }
}
